//! Commandes de veille, de suivi, de vérification, de parcours et de CV.
use crate::{now, App, Failure};
use opportunex_core::{
    account::{AccountError, Session},
    career,
    cv::{Coverage, Cv, Entry},
    data::Data,
    dossier,
    fetch::{self, FetchError},
    profile::{self, UserProfile},
    query::{self, Filters},
    scam, score, searches,
    tracking::Status,
    veille::{self, Item, Source, Tracked, VeilleError},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

impl From<VeilleError> for Failure {
    fn from(e: VeilleError) -> Self {
        Failure::code(e.code())
    }
}
impl From<FetchError> for Failure {
    fn from(e: FetchError) -> Self {
        Failure::code(e.code())
    }
}

/// Exécute sur la session ouverte ; refuse si elle est verrouillée.
pub(crate) fn with<T>(app: &App, work: impl FnOnce(&Session) -> Result<T>) -> Result<T> {
    app.lock_if_idle();
    let open = app.open();
    let open = open.as_ref().ok_or(AccountError::Unknown)?;
    work(&open.session)
}

#[derive(Serialize)]
pub struct Suggestion {
    name: String,
    url: String,
    category: String,
    zone: String,
    note: String,
    /// Un flux se lit dans l’application ; une page s’ouvre dans le navigateur.
    feed: bool,
}

/// Sites repérés par le projet. Aucun n'est actif tant que la personne ne l'a pas lu avec succès.
#[tauri::command]
pub fn catalogue(app: Shared<'_>) -> Vec<Suggestion> {
    app.data
        .sources
        .iter()
        .map(|s| Suggestion {
            name: s.name.clone(),
            url: s.url.clone(),
            category: s.category.clone(),
            zone: s.zone.clone(),
            note: s.note.clone(),
            feed: s.access == "flux",
        })
        .collect()
}

#[derive(Serialize)]
pub struct Overview {
    opportunities: usize,
    sources: usize,
    tracked: usize,
    profile_percent: u32,
    closing: Vec<Item>,
    recent: Vec<Item>,
}

#[tauri::command]
pub fn overview(app: Shared<'_>) -> Result<Overview> {
    with(&app, |s| {
        let all = veille::search(&s.store, &Filters::default(), now())?;
        let tracked = veille::tracked(&s.store, now())?.len();
        let closing = all
            .iter()
            .filter(|i| !i.expired && i.days_left.is_some_and(|d| d <= 30))
            .take(4)
            .cloned()
            .collect();
        let mut recent: Vec<Item> = all.iter().filter(|i| !i.expired).cloned().collect();
        recent.sort_by_key(|i| std::cmp::Reverse((i.checked_at, i.id)));
        recent.truncate(4);
        Ok(Overview {
            opportunities: all.len(),
            sources: veille::sources(&s.store)?.len(),
            tracked,
            profile_percent: profile::completeness(&profile::load(&s.store)?).percent,
            closing,
            recent,
        })
    })
}

#[tauri::command]
pub fn sources_list(app: Shared<'_>) -> Result<Vec<Source>> {
    with(&app, |s| Ok(veille::sources(&s.store)?))
}

pub(crate) fn session_id(app: &App) -> Result<String> {
    with(app, |s| Ok(s.id.clone()))
}

/// Le réseau est lu sans retenir la session ; rien n'est écrit si le profil a changé.
pub(crate) fn same_session<T>(
    app: &App,
    id: &str,
    work: impl FnOnce(&Session) -> Result<T>,
) -> Result<T> {
    with(app, |s| {
        if s.id != id {
            return Err(AccountError::Unknown.into());
        }
        work(s)
    })
}

#[tauri::command]
pub async fn source_add(app: Shared<'_>, name: String, address: String) -> Result<usize> {
    crate::blocking(app, move |a| {
        let id = session_id(a)?;
        let started = std::time::Instant::now();
        let (feed, items, kept) = fetch::discover_cached(&address, &Default::default())?;
        let ms = started.elapsed().as_millis();
        same_session(a, &id, |s| {
            let new = veille::record(&s.store, &name, &feed, &items, now())?;
            veille::timing(&s.store, &feed, ms)?;
            veille::save_cache(&s.store, &feed, &kept)?;
            Ok(new)
        })
    })
    .await
}

#[tauri::command]
pub async fn source_refresh(app: Shared<'_>, source: i64) -> Result<usize> {
    crate::blocking(app, move |a| {
        let id = session_id(a)?;
        let (known, prior) = with(a, |s| {
            let known = veille::source(&s.store, source)?;
            let prior = veille::cache(&s.store, &known.url)?;
            Ok((known, prior))
        })?;
        let started = std::time::Instant::now();
        let read = fetch::discover_cached(&known.url, &prior);
        let ms = started.elapsed().as_millis();
        match read {
            Ok((_, items, kept)) => same_session(a, &id, |s| {
                let new = veille::record(&s.store, &known.name, &known.url, &items, now())?;
                veille::save_cache(&s.store, &known.url, &kept)?;
                veille::timing(&s.store, &known.url, ms)?;
                Ok(new)
            }),
            Err(e) => {
                same_session(a, &id, |s| {
                    veille::record_failure(&s.store, source, e.code(), now())?;
                    Ok(veille::timing(&s.store, &known.url, ms)?)
                })?;
                Err(e.into())
            }
        }
    })
    .await
}

#[tauri::command]
pub fn source_readings(app: Shared<'_>, source: i64) -> Result<Vec<veille::Reading>> {
    with(&app, |s| Ok(veille::readings(&s.store, source)?))
}

#[tauri::command]
pub fn source_remove(app: Shared<'_>, source: i64) -> Result<()> {
    with(&app, |s| {
        // Un flux retiré n'est pas rajouté par la recherche automatique.
        let url = veille::source(&s.store, source)?.url;
        opportunex_core::autopilot::exclude(&s.store, &url)?;
        Ok(veille::remove_source(&s.store, source)?)
    })
}

#[tauri::command]
pub fn search_interpret(text: String) -> Filters {
    query::interpret(&text)
}

#[tauri::command(async)]
pub fn search_run(app: Shared<'_>, filters: Filters) -> Result<Vec<Item>> {
    with(&app, |s| {
        let items = searches::find(&s.store, &filters, now())?;
        searches::remember(&s.store, &filters, items.len(), now())?;
        Ok(items)
    })
}

#[derive(Serialize)]
pub struct Mark {
    id: i64,
    score: u32,
    eligibility: score::Eligibility,
}

/// Score et admissibilité de chaque résultat, pour le tri par pertinence.
#[tauri::command(async)]
pub fn search_marks(app: Shared<'_>, ids: Vec<i64>) -> Result<Vec<Mark>> {
    if ids.len() > 200 {
        return Err(Failure::code("input"));
    }
    with(&app, |s| {
        let who = opportunex_core::maincv::search_profile(&s.store, profile::load(&s.store)?)
            .map_err(opportunex_core::account::AccountError::from)?;
        veille::items(&s.store, &ids, now())?
            .iter()
            .map(|item| {
                let fit = veille::evaluate_for(&s.store, &app.data, &who, item, now())?;
                Ok(Mark {
                    id: item.id,
                    score: fit.score,
                    eligibility: fit.eligibility,
                })
            })
            .collect()
    })
}

#[tauri::command]
pub fn weights_view(app: Shared<'_>) -> Result<score::Weights> {
    with(&app, |s| Ok(veille::weights(&s.store)?))
}

#[tauri::command]
pub fn weights_save(app: Shared<'_>, weights: score::Weights) -> Result<()> {
    with(&app, |s| Ok(veille::set_weights(&s.store, weights)?))
}

#[tauri::command]
pub fn share_import(app: Shared<'_>, text: String) -> Result<i64> {
    with(&app, |s| {
        Ok(opportunex_core::share::read(&s.store, &text, now())?)
    })
}

#[derive(Serialize)]
pub struct Detail {
    item: Item,
    fit: score::Match,
    risk: scam::Report,
    summary: Vec<String>,
}

#[tauri::command(async)]
pub fn opportunity_detail(app: Shared<'_>, opportunity: i64) -> Result<Detail> {
    with(&app, |s| {
        let item = veille::item(&s.store, opportunity, now())?;
        let who = opportunex_core::maincv::search_profile(&s.store, profile::load(&s.store)?)
            .map_err(opportunex_core::account::AccountError::from)?;
        let fit = veille::evaluate_for(&s.store, &app.data, &who, &item, now())?;
        let text = format!("{} {}", item.title, item.body);
        let risk = veille::check_message(&app.data, &text, Some(&item.url));
        let summary = opportunex_core::summary::summarize(&item.body);
        Ok(Detail {
            item,
            fit,
            risk,
            summary,
        })
    })
}

#[tauri::command]
pub fn opportunity_add(
    app: Shared<'_>,
    url: String,
    title: String,
    organisation: String,
    body: String,
) -> Result<i64> {
    with(&app, |s| {
        Ok(veille::add_manual(
            &s.store,
            &url,
            &title,
            &organisation,
            &body,
            now(),
        )?)
    })
}

/// Ouvre l'adresse enregistrée dans le navigateur ; l'interface ne choisit jamais l'adresse.
#[tauri::command]
pub fn opportunity_open(app: Shared<'_>, opportunity: i64) -> Result<()> {
    let url = with(
        &app,
        |s| Ok(veille::item(&s.store, opportunity, now())?.url),
    )?;
    open_url(&url)
}

/// Ouvre une adresse publique dans le navigateur.
pub(crate) fn open_url(url: &str) -> Result<()> {
    let url = opportunex_core::net::check_url(url).map_err(|_| Failure::code("address"))?;
    #[cfg(windows)]
    let mut command = {
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url.as_str()]);
        c
    };
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url.as_str());
        c
    };
    #[cfg(any(windows, target_os = "linux"))]
    {
        command.spawn().map_err(|_| Failure::code("internal"))?;
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = url;
        Err(Failure::code("platform"))
    }
}

/// N'ouvre que des adresses du catalogue livré.
#[tauri::command]
pub fn catalogue_open(app: Shared<'_>, address: String) -> Result<()> {
    if !app.data.sources.iter().any(|s| s.url == address) {
        return Err(Failure::code("address"));
    }
    open_url(&address)
}

#[tauri::command]
pub fn follow(app: Shared<'_>, opportunity: i64) -> Result<()> {
    with(&app, |s| Ok(veille::follow(&s.store, opportunity, now())?))
}

#[tauri::command]
pub fn unfollow(app: Shared<'_>, opportunity: i64) -> Result<()> {
    with(&app, |s| Ok(veille::unfollow(&s.store, opportunity)?))
}

#[tauri::command]
pub fn advance(app: Shared<'_>, opportunity: i64, to: Status) -> Result<()> {
    with(&app, |s| {
        Ok(veille::advance(&s.store, opportunity, to, now())?)
    })
}

#[tauri::command]
pub fn save_note(app: Shared<'_>, opportunity: i64, text: String) -> Result<()> {
    with(&app, |s| Ok(veille::note(&s.store, opportunity, &text)?))
}

#[tauri::command]
pub fn tracked(app: Shared<'_>) -> Result<Vec<Tracked>> {
    with(&app, |s| {
        dossier::archive_closed(&s.store, now())?;
        Ok(veille::tracked(&s.store, now())?)
    })
}

#[tauri::command]
pub fn scam_check(app: Shared<'_>, text: String, url: String) -> scam::Report {
    veille::check_message(&app.data, &text, Some(&url))
}

#[derive(Serialize)]
pub struct Path {
    id: String,
    name: String,
    name_en: String,
    family: String,
    score: u32,
    have: Vec<String>,
    missing: Vec<String>,
    steps: Vec<career::Step>,
}
#[derive(Serialize)]
pub struct Orientation {
    families: Vec<String>,
    skills: Vec<String>,
    paths: Vec<Path>,
}

#[tauri::command]
pub fn orientation(app: Shared<'_>, families: Vec<String>, hours: u32) -> Result<Orientation> {
    let skills: Vec<String> = with(&app, |s| {
        Ok(profile::load(&s.store)?
            .skills
            .into_iter()
            .map(|k| k.name)
            .collect())
    })?;
    let data: &Data = &app.data;
    let mut known = data.skills_in(&skills.join(" ; "));
    known.extend(skills.iter().cloned());
    let beginner = career::Beginner {
        skills: known,
        interests: families,
    };
    let paths = career::orient(data, &beginner, 5)
        .into_iter()
        .filter_map(|p| {
            let job = data.jobs.iter().find(|j| j.id == p.job)?;
            Some(Path {
                id: job.id.clone(),
                name: job.name.clone(),
                name_en: job.name_en.clone(),
                family: job.family.clone(),
                score: p.score,
                steps: career::plan(job, &p.missing, hours.clamp(1, 60)),
                have: p.have,
                missing: p.missing,
            })
        })
        .collect();
    let mut all: Vec<String> = data.jobs.iter().map(|j| j.family.clone()).collect();
    all.sort();
    all.dedup();
    Ok(Orientation {
        families: all,
        skills,
        paths,
    })
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CvExtra {
    target: String,
    phone: String,
}
const CV_KEY: &str = "cv";

fn french_month(value: &str) -> String {
    value
        .split_once('-')
        .map_or_else(|| value.to_string(), |(y, m)| format!("{m}/{y}"))
}

/// Le CV ne contient que ce que la personne a saisi.
fn build(s: &Session, p: UserProfile, extra: &CvExtra) -> Cv {
    let links = [
        p.links.portfolio,
        p.links.linkedin,
        p.links.github,
        p.links.website,
    ];
    Cv {
        name: if p.name.is_empty() {
            s.name.clone()
        } else {
            p.name
        },
        target: extra.target.clone(),
        email: s.email.clone(),
        phone: extra.phone.clone(),
        city: p.city,
        links: links.into_iter().filter(|x| !x.is_empty()).collect(),
        summary: if p.summary_validated {
            p.summary
        } else {
            String::new()
        },
        skills: p.skills.into_iter().map(|k| k.name).collect(),
        projects: vec![],
        experience: p
            .experience
            .into_iter()
            .map(|e| Entry {
                title: e.role,
                place: e.employer,
                to: if e.end.is_empty() && !e.start.is_empty() {
                    "en cours".into()
                } else {
                    french_month(&e.end)
                },
                from: french_month(&e.start),
                facts: e
                    .missions
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect(),
            })
            .collect(),
        education: p
            .education
            .into_iter()
            .map(|e| {
                let year = e.year.map(|y| y.to_string()).unwrap_or_default();
                Entry {
                    title: [e.level, e.field]
                        .into_iter()
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join(" "),
                    place: e.school,
                    from: String::new(),
                    to: year,
                    facts: vec![],
                }
            })
            .collect(),
        languages: p
            .languages
            .into_iter()
            .map(|l| format!("{} {}", l.name, l.cefr).trim().to_string())
            .collect(),
    }
}

fn current(s: &Session) -> Result<(Cv, CvExtra)> {
    let extra: CvExtra = s
        .store
        .setting(CV_KEY)
        .map_err(AccountError::from)?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    Ok((build(s, profile::load(&s.store)?, &extra), extra))
}

#[derive(Serialize)]
pub struct CvView {
    extra: CvExtra,
    text: String,
    checks: Vec<&'static str>,
}
fn view(s: &Session) -> Result<CvView> {
    let (cv, extra) = current(s)?;
    Ok(CvView {
        text: cv.text(),
        checks: cv.check(),
        extra,
    })
}

#[tauri::command]
pub fn cv_view(app: Shared<'_>) -> Result<CvView> {
    with(&app, view)
}

#[tauri::command]
pub fn cv_save(app: Shared<'_>, extra: CvExtra) -> Result<CvView> {
    if extra.target.len() > 200 || extra.phone.len() > 40 {
        return Err(Failure::code("address"));
    }
    with(&app, |s| {
        let json = serde_json::to_string(&extra).map_err(|_| Failure::code("internal"))?;
        s.store
            .set_setting(CV_KEY, &json)
            .map_err(AccountError::from)?;
        view(s)
    })
}

#[tauri::command]
pub fn cv_coverage(app: Shared<'_>, opportunity: i64) -> Result<Coverage> {
    with(&app, |s| {
        let item = veille::item(&s.store, opportunity, now())?;
        let (cv, _) = current(s)?;
        Ok(cv.coverage(&app.data, &format!("{} {}", item.title, item.body)))
    })
}

/// Écrit le document Word dans Téléchargements sans jamais remplacer un fichier.
#[tauri::command]
pub fn cv_export(app: Shared<'_>, handle: AppHandle) -> Result<String> {
    let bytes = with(&app, |s| {
        current(s)?.0.docx().map_err(|_| Failure::code("internal"))
    })?;
    let dir = handle
        .path()
        .download_dir()
        .map_err(|_| Failure::code("disk"))?;
    std::fs::create_dir_all(&dir).map_err(|_| Failure::code("disk"))?;
    for n in 1..1000 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let path = dir.join(format!("CV Opportunex{suffix}.docx"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                std::io::Write::write_all(&mut file, &bytes).map_err(|_| Failure::code("disk"))?;
                return Ok(path.display().to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(Failure::code("disk")),
        }
    }
    Err(Failure::code("disk"))
}
