//! Veille et suivi : sources choisies, annonces réellement lues, recherche locale,
//! évaluation expliquée et étapes de candidature. Rien n'est inventé ni deviné.
use crate::{
    data::Data,
    dedup::canonical_url,
    extract::{deadline, FeedItem},
    profile::UserProfile,
    query::{interpret, Filters},
    scam, score,
    store::Store,
    text::{fold, words},
    tracking::{self, Status},
};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum VeilleError {
    #[error("élément introuvable")]
    Missing,
    #[error("saisie refusée")]
    Invalid,
    #[error("changement d'étape interdit")]
    Step,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}
impl VeilleError {
    pub fn code(&self) -> &'static str {
        match self {
            VeilleError::Missing => "unknown",
            VeilleError::Invalid => "address",
            VeilleError::Step => "step",
            VeilleError::Database(_) => "database",
        }
    }
}
type Result<T> = std::result::Result<T, VeilleError>;

/// Jour civil (UTC) d'un instant Unix, au format `AAAA-MM-JJ`.
pub fn date(now: u64) -> String {
    let z = (now / 86_400) as i64 + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn day_number(date: &str) -> Option<i64> {
    let mut parts = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let y = y - i64::from(m <= 2);
    let era = y / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

/// Retire le balisage d'un extrait de flux.
pub fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    let out = numeric(&out)
        .replace("&nbsp;", " ")
        .replace("&rsquo;", "’")
        .replace("&hellip;", "…")
        .replace("&quot;", "\"")
        .replace("&amp;", "&");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Décode `&#46;` et `&#x2e;` ; une référence invalide reste telle quelle.
fn numeric(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("&#") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let code = &rest[2..end];
            let n = match code.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => code.parse().ok()?,
            };
            Some((char::from_u32(n)?, end + 1))
        });
        match decoded {
            Some((c, used)) => {
                out.push(c);
                rest = &rest[used..];
            }
            None => {
                out.push_str("&#");
                rest = &rest[2..];
            }
        }
    }
    out + rest
}

#[derive(Debug, Serialize)]
pub struct Source {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub checked_at: Option<i64>,
    pub error: Option<String>,
}

pub fn sources(store: &Store) -> Result<Vec<Source>> {
    let mut q = store
        .c
        .prepare("SELECT id,name,url,checked_at,error FROM source ORDER BY name")?;
    let rows = q.query_map([], |r| {
        Ok(Source {
            id: r.get(0)?,
            name: r.get(1)?,
            url: r.get(2)?,
            checked_at: r.get(3)?,
            error: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn source(store: &Store, id: i64) -> Result<Source> {
    sources(store)?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or(VeilleError::Missing)
}

/// Enregistre une source déjà lue avec succès et ses annonces ; rend le nombre de nouvelles.
pub fn record(store: &Store, name: &str, url: &str, items: &[FeedItem], now: u64) -> Result<usize> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(VeilleError::Invalid);
    }
    store.c.execute(
        "INSERT INTO source(name,url,added_at,checked_at) VALUES(?1,?2,?3,?3)
         ON CONFLICT(url) DO UPDATE SET checked_at=?3, error=NULL",
        params![name, url, now as i64],
    )?;
    let mut new = 0;
    for item in items {
        let (title, body) = (plain(&item.title), plain(&item.description));
        if title.is_empty() || canonical_url(&item.link).is_none() {
            continue;
        }
        let limit = deadline(&format!("{title}. {body}")).value;
        let added = store.add(
            &item.link,
            &title,
            name,
            &body,
            limit.as_deref(),
            now as i64,
        )?;
        new += usize::from(added);
        if !added {
            update(store, &item.link, &title, &body, limit.as_deref(), now)?;
        }
    }
    store.expire(&date(now))?;
    Ok(new)
}

/// Reprend une annonce modifiée à la source ; une date retirée du flux n'efface pas l'ancienne.
fn update(
    store: &Store,
    link: &str,
    title: &str,
    body: &str,
    limit: Option<&str>,
    now: u64,
) -> Result<()> {
    let canon = canonical_url(link).ok_or(VeilleError::Invalid)?;
    let id: Option<i64> = store
        .c
        .query_row(
            "SELECT id FROM opportunity WHERE url=?1 AND organisation IS NOT NULL
             AND (title<>?2 OR body<>?3 OR (?4 IS NOT NULL AND deadline IS NOT ?4))",
            params![canon, title, body, limit],
            |r| r.get(0),
        )
        .optional()?;
    let Some(id) = id else { return Ok(()) };
    store.c.execute(
        "UPDATE opportunity SET title=?2, body=?3, deadline=coalesce(?4,deadline), status='active'
         WHERE id=?1",
        params![id, title, body, limit],
    )?;
    crate::watch::changed(store, id, title, body, now)
}

pub fn record_failure(store: &Store, id: i64, code: &str) -> Result<()> {
    store
        .c
        .execute("UPDATE source SET error=?2 WHERE id=?1", params![id, code])?;
    Ok(())
}

/// Retire la source ; les annonces déjà lues restent, avec leur provenance.
pub fn remove_source(store: &Store, id: i64) -> Result<()> {
    store.c.execute("DELETE FROM source WHERE id=?", [id])?;
    Ok(())
}

/// Ajout à la main d'une annonce vue ailleurs.
pub fn add_manual(
    store: &Store,
    url: &str,
    title: &str,
    organisation: &str,
    body: &str,
    now: u64,
) -> Result<i64> {
    let (title, organisation, body) = (title.trim(), organisation.trim(), body.trim());
    if title.is_empty() || title.len() > 300 || body.len() > 20_000 || organisation.len() > 200 {
        return Err(VeilleError::Invalid);
    }
    crate::net::check_url(url.trim()).map_err(|_| VeilleError::Invalid)?;
    let canon = canonical_url(url.trim()).ok_or(VeilleError::Invalid)?;
    let limit = deadline(&format!("{title}. {body}")).value;
    store.add(
        url.trim(),
        title,
        organisation,
        body,
        limit.as_deref(),
        now as i64,
    )?;
    store.expire(&date(now))?;
    Ok(store
        .c
        .query_row("SELECT id FROM opportunity WHERE url=?", [canon], |r| {
            r.get(0)
        })?)
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub organisation: String,
    pub body: String,
    pub deadline: Option<String>,
    pub days_left: Option<i64>,
    pub expired: bool,
    pub checked_at: i64,
    pub category: Option<String>,
    pub tracked: Option<Status>,
}

fn status_of(json: Option<String>) -> Option<Status> {
    json.and_then(|s| serde_json::from_str(&s).ok())
}

fn all(store: &Store, now: u64) -> Result<Vec<Item>> {
    store.expire(&date(now))?;
    let today = day_number(&date(now)).unwrap_or(0);
    let mut q = store.c.prepare(
        "SELECT o.id,o.url,o.title,o.organisation,o.body,o.deadline,o.status,o.checked_at,t.status
         FROM opportunity o LEFT JOIN tracked t ON t.opportunity_id=o.id
         ORDER BY o.status='expiree', o.deadline IS NULL, o.deadline, o.checked_at DESC, o.id DESC",
    )?;
    let rows = q.query_map([], |r| {
        let title: String = r.get(2)?;
        let body: String = r.get(4)?;
        let limit: Option<String> = r.get(5)?;
        Ok(Item {
            id: r.get(0)?,
            url: r.get(1)?,
            category: interpret(&title).category,
            title,
            organisation: r.get(3)?,
            body,
            days_left: limit.as_deref().and_then(day_number).map(|d| d - today),
            deadline: limit,
            expired: r.get::<_, String>(6)? == "expiree",
            checked_at: r.get(7)?,
            tracked: status_of(r.get(8)?),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Un filtre ne garde que les annonces dont le texte le mentionne réellement.
pub fn search(store: &Store, filters: &Filters, now: u64) -> Result<Vec<Item>> {
    let wanted: Vec<String> = filters.keywords.iter().flat_map(|k| words(k)).collect();
    Ok(all(store, now)?
        .into_iter()
        .filter(|item| {
            let text = format!("{} {} {}", item.title, item.organisation, item.body);
            let seen = interpret(&text);
            let have = words(&text);
            filters.category.as_ref().is_none_or(|c| {
                seen.category.as_ref() == Some(c) || item.category.as_ref() == Some(c)
            }) && filters
                .level
                .as_ref()
                .is_none_or(|l| seen.level.as_ref() == Some(l))
                && (filters.countries.is_empty()
                    || filters.countries.iter().any(|c| seen.countries.contains(c)))
                && (!filters.remote || seen.remote)
                && filters
                    .funding
                    .as_ref()
                    .is_none_or(|_| seen.funding.is_some())
                && wanted.iter().all(|w| have.contains(w))
        })
        .take(200)
        .collect())
}

pub fn item(store: &Store, id: i64, now: u64) -> Result<Item> {
    all(store, now)?
        .into_iter()
        .find(|i| i.id == id)
        .ok_or(VeilleError::Missing)
}

fn level(name: &str) -> u8 {
    match interpret(name).level.as_deref() {
        Some("secondaire") => 1,
        Some("licence") => 2,
        Some("master") => 3,
        Some("doctorat") => 4,
        _ => 0,
    }
}

/// Années d'expérience, sans compter deux fois des périodes qui se recouvrent.
fn years(p: &UserProfile, today: &str) -> u8 {
    let month = |s: &str| {
        let (y, m) = s.split_once('-')?;
        Some(y.parse::<i32>().ok()? * 12 + m.get(..2)?.parse::<i32>().ok()?)
    };
    let mut months = std::collections::HashSet::new();
    for e in &p.experience {
        let end = if e.end.is_empty() { today } else { &e.end };
        if let (Some(a), Some(b)) = (month(&e.start), month(end)) {
            months.extend(a..b);
        }
    }
    (months.len() / 12).min(60) as u8
}

/// Compare le profil à l'annonce ; un critère non publié n'entre pas dans le calcul.
pub fn evaluate(data: &Data, profile: &UserProfile, item: &Item, now: u64) -> score::Match {
    let text = format!("{} {}", item.title, item.body);
    let seen = interpret(&text);
    let mine: Vec<String> = profile.skills.iter().map(|s| s.name.clone()).collect();
    let mut skills = data.skills_in(&mine.join(" ; "));
    skills.extend(mine);
    let p = score::Profile {
        skills,
        level: profile
            .education
            .iter()
            .map(|e| level(&e.level))
            .max()
            .unwrap_or(0),
        years: years(profile, &date(now)),
        country: interpret(&profile.country)
            .countries
            .first()
            .cloned()
            .unwrap_or_default(),
        languages: profile.languages.iter().map(|l| l.name.clone()).collect(),
        goals: profile.goals.clone(),
    };
    let o = score::Offer {
        skills: data.skills_in(&text),
        level: seen.level.as_deref().map(level),
        years: None,
        countries: seen.countries,
        remote: seen.remote,
        languages: vec![],
        category: item.category.clone().or(seen.category).unwrap_or_default(),
        days_left: item.days_left,
    };
    score::compare(&p, &o)
}

/// Domaines du catalogue livré, pour repérer les imitations.
pub fn official_domains(data: &Data) -> Vec<String> {
    data.sources
        .iter()
        .filter_map(|s| url::Url::parse(&s.url).ok())
        .filter_map(|u| Some(u.host_str()?.trim_start_matches("www.").to_string()))
        .collect()
}

pub fn check_message(data: &Data, text: &str, url: Option<&str>) -> scam::Report {
    let domains = official_domains(data);
    let domains: Vec<&str> = domains.iter().map(String::as_str).collect();
    // Une adresse collée dans le message est contrôlée elle aussi.
    let found = text
        .split_whitespace()
        .find(|w| fold(w).starts_with("http"));
    scam::analyse(&scam::Context {
        text,
        url: url.filter(|u| !u.trim().is_empty()).or(found),
        official_domains: &domains,
    })
}

pub fn follow(store: &Store, id: i64, now: u64) -> Result<()> {
    item(store, id, now)?;
    let status = serde_json::to_string(&Status::AExaminer).map_err(|_| VeilleError::Invalid)?;
    store.c.execute(
        "INSERT OR IGNORE INTO tracked(opportunity_id,status,updated_at) VALUES(?1,?2,?3)",
        params![id, status, now as i64],
    )?;
    Ok(())
}

/// Seule la personne fait avancer une candidature.
pub fn advance(store: &Store, id: i64, to: Status, now: u64) -> Result<()> {
    let from: Option<String> = store
        .c
        .query_row(
            "SELECT status FROM tracked WHERE opportunity_id=?",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let from = status_of(from).ok_or(VeilleError::Missing)?;
    let to = tracking::change(from, to, true).map_err(|_| VeilleError::Step)?;
    let json = serde_json::to_string(&to).map_err(|_| VeilleError::Invalid)?;
    store.c.execute(
        "UPDATE tracked SET status=?2, updated_at=?3 WHERE opportunity_id=?1",
        params![id, json, now as i64],
    )?;
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct Tracked {
    #[serde(flatten)]
    pub item: Item,
    pub note: String,
    pub next: Vec<Status>,
}

pub fn tracked(store: &Store, now: u64) -> Result<Vec<Tracked>> {
    let mut out = vec![];
    for item in all(store, now)? {
        let Some(status) = item.tracked else { continue };
        let note = store.c.query_row(
            "SELECT note FROM tracked WHERE opportunity_id=?",
            [item.id],
            |r| r.get(0),
        )?;
        let next = tracking::ALL
            .into_iter()
            .filter(|to| tracking::change(status, *to, true).is_ok())
            .collect();
        out.push(Tracked { item, note, next });
    }
    Ok(out)
}

pub fn note(store: &Store, id: i64, text: &str) -> Result<()> {
    if text.len() > 4000 {
        return Err(VeilleError::Invalid);
    }
    let n = store.c.execute(
        "UPDATE tracked SET note=?2 WHERE opportunity_id=?1",
        params![id, text],
    )?;
    (n == 1).then_some(()).ok_or(VeilleError::Missing)
}

pub fn unfollow(store: &Store, id: i64) -> Result<()> {
    store
        .c
        .execute("DELETE FROM tracked WHERE opportunity_id=?", [id])?;
    Ok(())
}
