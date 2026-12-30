//! Recherche automatique (M13) : lit les flux du catalogue utiles au profil et signale ce qui
//! correspond. Éteinte tant que la personne ne l'allume pas ; elle ne postule à rien.
use crate::{
    data::{Data, Source},
    extract::FeedItem,
    profile::UserProfile,
    query::interpret,
    store::Store,
    text::words,
    veille::{self, Item, VeilleError},
    watch,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, VeilleError>;

const KEY: &str = "autopilot";
/// Flux lus à chaque passage ; les autres suivent aux passages suivants.
pub const PER_RUN: usize = 24;
const ALERTS_PER_RUN: usize = 15;
/// Après autant d'échecs de suite, un flux n'est retenté qu'au bout d'une semaine.
const FAILURES_BEFORE_REST: u32 = 3;
const REST: i64 = 7 * 86_400;
const AFRICA: &str = "CM CI SN GA CG CD TD CF GQ BJ TG BF ML NE GN NG GH KE ZA UG TZ RW ET MA DZ TN EG MU NA BW ZM ZW MW MZ AO";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Seen {
    pub at: i64,
    pub failures: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Auto {
    pub enabled: bool,
    pub every_hours: u32,
    pub min_score: u32,
    pub next_run: i64,
    pub last_run: i64,
    pub last_read: u32,
    pub last_failed: u32,
    pub last_found: u32,
    /// Flux retirés par la personne : jamais rajoutés d'office.
    pub excluded: BTreeSet<String>,
    pub seen: BTreeMap<String, Seen>,
}
impl Default for Auto {
    fn default() -> Self {
        Auto {
            enabled: false,
            every_hours: 24,
            min_score: 0,
            next_run: 0,
            last_run: 0,
            last_read: 0,
            last_failed: 0,
            last_found: 0,
            excluded: BTreeSet::new(),
            seen: BTreeMap::new(),
        }
    }
}

pub fn load(store: &Store) -> Result<Auto> {
    Ok(store
        .setting(KEY)?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default())
}

fn save(store: &Store, auto: &Auto) -> Result<()> {
    let json = serde_json::to_string(auto).map_err(|_| VeilleError::Invalid)?;
    store.set_setting(KEY, &json)?;
    Ok(())
}

/// Réglage choisi par la personne ; une activation déclenche un passage immédiat.
pub fn configure(
    store: &Store,
    enabled: bool,
    every_hours: u32,
    min_score: u32,
    now: u64,
) -> Result<()> {
    if !(6..=24 * 30).contains(&every_hours) || min_score > 100 {
        return Err(VeilleError::Invalid);
    }
    let mut auto = load(store)?;
    if enabled && !auto.enabled {
        auto.next_run = now as i64;
    }
    (auto.enabled, auto.every_hours, auto.min_score) = (enabled, every_hours, min_score);
    save(store, &auto)
}

pub fn exclude(store: &Store, url: &str) -> Result<()> {
    let mut auto = load(store)?;
    auto.excluded.insert(url.to_string());
    save(store, &auto)
}

/// Catégories d'annonces voulues d'après les objectifs ; vide quand rien n'est choisi.
pub fn wanted(profile: &UserProfile) -> BTreeSet<&'static str> {
    profile
        .goals
        .iter()
        .flat_map(|g| -> &[&str] {
            match g.as_str() {
                "emploi" => &["emploi"],
                "stage" | "alternance" => &["stage", "emploi"],
                "mission" => &["emploi", "marche_public"],
                "bourse" => &["bourse"],
                "formation" | "mentorat" => &["formation"],
                "concours" | "evenement" => &["concours"],
                "subvention" | "financement" | "incubation" => &["subvention"],
                "marche_public" => &["marche_public"],
                "benevolat" => &["emploi", "formation"],
                "mobilite" => &["bourse", "formation", "emploi"],
                "aide_sociale" => &["aide_sociale", "subvention"],
                _ => &[],
            }
        })
        .copied()
        .collect()
}

/// La catégorie du catalogue (colonne 3) sert-elle l'un des objectifs ?
fn serves(category: &str, wanted: &BTreeSet<&str>) -> bool {
    if wanted.is_empty() || category == "presse" {
        return true;
    }
    wanted.iter().any(|w| match *w {
        "emploi" => matches!(category, "emploi" | "volontariat"),
        "stage" => category == "stage",
        "bourse" => matches!(category, "bourse" | "recherche"),
        "formation" => category == "formation",
        "concours" => category == "concours",
        "subvention" => matches!(category, "subvention" | "financement" | "agriculture"),
        "marche_public" => category == "marche",
        "aide_sociale" => matches!(category, "subvention" | "financement"),
        _ => false,
    })
}

/// Un titre de presse n'est retenu que s'il annonce quelque chose à quoi répondre : parler
/// d'emploi ou de bourses ne suffit pas.
fn announces(title: &str) -> bool {
    const CALLS: &str = "recrute|recrutement|offre d|appel a|appel d|avis d|concours d|bourse|postulez|candidatures|apply|applications|call for|vacancy|vacancies|hiring|recruitment|scholarship|fellowship|internship|grant|tender";
    let title = format!(" {} ", words(title).join(" "));
    CALLS.split('|').any(|c| title.contains(&format!(" {c} ")))
}

/// Catégorie d'une annonce : son texte, sinon la nature du flux qui la publie.
fn category_of(item: &Item, source: Option<&str>) -> Option<String> {
    let said = || {
        item.category
            .clone()
            .or_else(|| interpret(&item.body).category)
    };
    match source {
        Some("presse") => announces(&item.title).then(said).flatten(),
        Some(kind) => item.category.clone().or_else(|| {
            match kind {
                "emploi" | "volontariat" => Some("emploi"),
                "stage" => Some("stage"),
                "bourse" => Some("bourse"),
                "concours" => Some("concours"),
                "formation" => Some("formation"),
                "marche" => Some("marche_public"),
                "subvention" | "financement" => Some("subvention"),
                _ => None,
            }
            .map(String::from)
            .or_else(said)
        }),
        None => said(),
    }
}

/// Rang d'une zone pour ce profil ; `None` quand elle n'a pas à être lue.
fn zone_rank(zone: &str, category: &str, profile: &UserProfile) -> Option<u8> {
    let home = interpret(&profile.country)
        .countries
        .first()
        .cloned()
        .unwrap_or_else(|| "CM".into());
    let places = profile.locations.join(" ; ");
    let elsewhere = interpret(&places).countries;
    if zone == home {
        return Some(0);
    }
    if zone == "AF" && AFRICA.contains(&home) || elsewhere.iter().any(|c| c == zone) {
        return Some(1);
    }
    match zone {
        "INT" => Some(2),
        "DIST" => Some(3),
        // Les bourses et formations d'autres pays s'adressent souvent aux étrangers.
        _ if matches!(category, "bourse" | "formation" | "recherche") => Some(4),
        _ if profile.goals.iter().any(|g| g == "mobilite") => Some(4),
        _ => None,
    }
}

/// Nombre de flux que ce profil fait lire, tous passages confondus.
pub fn count(data: &Data, profile: &UserProfile, auto: &Auto) -> usize {
    let wanted = wanted(profile);
    data.sources
        .iter()
        .filter(|s| s.access == "flux" && !auto.excluded.contains(&s.url))
        .filter(|s| serves(&s.category, &wanted))
        .filter(|s| zone_rank(&s.zone, &s.category, profile).is_some())
        .count()
}

/// Flux à lire maintenant : jamais lus d'abord (les plus proches en premier), puis les plus anciens.
pub fn plan<'a>(data: &'a Data, profile: &UserProfile, auto: &Auto, now: u64) -> Vec<&'a Source> {
    let wanted = wanted(profile);
    let now = now as i64;
    let mut found: Vec<(i64, u8, &Source)> = data
        .sources
        .iter()
        .filter(|s| s.access == "flux" && !auto.excluded.contains(&s.url))
        .filter(|s| serves(&s.category, &wanted))
        .filter_map(|s| {
            let rank = zone_rank(&s.zone, &s.category, profile)?;
            let seen = auto.seen.get(&s.url).cloned().unwrap_or_default();
            let resting = seen.failures >= FAILURES_BEFORE_REST && now - seen.at < REST;
            (!resting && now - seen.at >= 3600).then_some((seen.at, rank, s))
        })
        .collect();
    found.sort_by_key(|&(at, rank, _)| (at, rank));
    found.truncate(PER_RUN);
    found.into_iter().map(|(_, _, s)| s).collect()
}

/// Enregistre la lecture d'un flux. De la presse, seules les annonces d'opportunités sont gardées.
pub fn record(
    store: &Store,
    source: &Source,
    read: std::result::Result<(String, Vec<FeedItem>), &str>,
    now: u64,
) -> Result<bool> {
    let mut auto = load(store)?;
    let seen = auto.seen.entry(source.url.clone()).or_default();
    seen.at = now as i64;
    let ok = match read {
        Ok((url, mut items)) => {
            if source.category == "presse" {
                items.retain(|i| announces(&veille::plain(&i.title)));
            }
            seen.failures = 0;
            veille::record(store, &source.name, &url, &items, now)?;
            true
        }
        Err(_) => {
            seen.failures += 1;
            false
        }
    };
    save(store, &auto)?;
    Ok(ok)
}

/// Annonce retenue. Le score n'est donné que si au moins deux critères ont pu être comparés.
pub struct Fit {
    pub item: Item,
    pub score: Option<u32>,
}

/// Annonces ouvertes qui répondent aux objectifs, les plus proches du profil en tête.
pub fn matches(store: &Store, data: &Data, profile: &UserProfile, now: u64) -> Result<Vec<Fit>> {
    let wanted = wanted(profile);
    let auto = load(store)?;
    let kinds: BTreeMap<&str, &str> = data
        .sources
        .iter()
        .map(|s| (s.name.as_str(), s.category.as_str()))
        .collect();
    let weights = veille::weights(store)?;
    let mut found: Vec<Fit> = veille::open_items(store, now)?
        .into_iter()
        .filter_map(|item| {
            let category = category_of(&item, kinds.get(item.organisation.as_str()).copied())?;
            if !wanted.is_empty() && !wanted.contains(category.as_str()) {
                return None;
            }
            let mut fit = veille::evaluate(data, profile, &item, now);
            crate::score::reweigh(&mut fit, &weights, item.expired);
            let known = fit.lines.iter().filter(|l| l.percent.is_some()).count();
            let score = (known >= 2).then_some(fit.score);
            score
                .is_none_or(|n| n >= auto.min_score)
                .then_some(Fit { item, score })
        })
        .collect();
    found.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(b.item.checked_at.cmp(&a.item.checked_at))
    });
    found.truncate(60);
    Ok(found)
}

/// Clôt un passage : alertes pour ce qui est arrivé depuis son début, prochaine échéance.
pub fn finish(
    store: &Store,
    data: &Data,
    profile: &UserProfile,
    (read, failed): (u32, u32),
    started: u64,
    now: u64,
) -> Result<u32> {
    let mut found = 0;
    for Fit { item, score } in matches(store, data, profile, now)?
        .into_iter()
        .filter(|f| f.item.checked_at >= started as i64)
        .take(ALERTS_PER_RUN)
    {
        let key = format!("auto:{}", item.id);
        found += u32::from(watch::alert(
            store,
            &key,
            "auto",
            Some(item.id),
            &item.title,
            &score.map(|n| format!("{n} %")).unwrap_or_default(),
            now,
        )?);
    }
    let mut auto = load(store)?;
    auto.last_run = now as i64;
    (auto.last_read, auto.last_failed, auto.last_found) = (read, failed, found);
    auto.next_run = now as i64 + i64::from(auto.every_hours) * 3600;
    save(store, &auto)?;
    Ok(found)
}
