//! Profil personnel (EF-02) : rien n'est obligatoire et rien n'est inventé.
//! Il est rangé dans la base chiffrée du coffre ouvert.
use crate::store::Store;
use serde::{Deserialize, Serialize};

const KEY: &str = "profile";
const SHORT: usize = 200;
const LONG: usize = 4000;
const ROWS: usize = 50;

/// Les 16 objectifs proposés (identifiant, français, anglais). Liste à approuver
/// par le propriétaire : les dossiers en annoncent 16 sans les nommer.
pub const GOALS: [(&str, &str, &str); 16] = [
    ("emploi", "Trouver un emploi", "Find a job"),
    ("stage", "Trouver un stage", "Find an internship"),
    (
        "alternance",
        "Trouver une alternance",
        "Find an apprenticeship",
    ),
    (
        "mission",
        "Trouver des missions indépendantes",
        "Find freelance work",
    ),
    ("bourse", "Obtenir une bourse", "Win a scholarship"),
    ("formation", "Suivre une formation", "Take a course"),
    (
        "concours",
        "Participer à des concours",
        "Enter competitions",
    ),
    ("subvention", "Obtenir une subvention", "Get a grant"),
    ("financement", "Financer un projet", "Fund a project"),
    ("incubation", "Rejoindre un incubateur", "Join an incubator"),
    (
        "marche_public",
        "Répondre à des marchés publics",
        "Bid on public tenders",
    ),
    ("benevolat", "Faire du bénévolat", "Volunteer"),
    ("mentorat", "Trouver un mentor", "Find a mentor"),
    ("mobilite", "Partir à l’étranger", "Move or study abroad"),
    ("evenement", "Participer à des événements", "Attend events"),
    (
        "aide_sociale",
        "Obtenir une aide sociale",
        "Get social assistance",
    ),
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserProfile {
    pub name: String,
    pub country: String,
    pub city: String,
    pub language: String,
    pub status: String,
    pub locations: Vec<String>,
    pub mobility: String,
    /// Vide, `remote`, `hybrid` ou `onsite`.
    pub work_modes: Vec<String>,
    pub links: Links,
    pub education: Vec<Education>,
    pub certifications: Vec<String>,
    pub distinctions: Vec<String>,
    pub experience: Vec<Experience>,
    pub skills: Vec<Skill>,
    pub languages: Vec<Language>,
    pub goals: Vec<String>,
    pub free_goals: Vec<String>,
    pub project: Project,
    pub organisation: Organisation,
    pub summary: String,
    pub summary_validated: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Links {
    pub portfolio: String,
    pub linkedin: String,
    pub github: String,
    pub website: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Education {
    pub level: String,
    pub field: String,
    pub school: String,
    pub year: Option<u16>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Experience {
    pub role: String,
    pub employer: String,
    /// `AAAA-MM` ; `end` vide = en cours.
    pub start: String,
    pub end: String,
    pub missions: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skill {
    pub name: String,
    /// 1 débutant … 4 expert ; 0 = non précisé.
    pub level: u8,
    pub transversal: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Language {
    pub name: String,
    /// Niveau CECRL, `A1` à `C2`, ou vide.
    pub cefr: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub category: String,
    pub description: String,
    pub stage: String,
    pub need: String,
    pub min: Option<u64>,
    pub max: Option<u64>,
    pub currency: String,
    pub country: String,
    pub beneficiaries: String,
    pub legal_status: String,
    pub schedule: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Organisation {
    pub name: String,
    pub sector: String,
    pub status: String,
    pub country: String,
    pub annual_budget: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Completeness {
    pub percent: u32,
    /// Champs vides qui amélioreraient la pertinence.
    pub missing: Vec<&'static str>,
}

#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("valeur refusée : {0}")]
    Invalid(&'static str),
    #[error("profil enregistré illisible")]
    Corrupt,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

pub fn load(store: &Store) -> Result<UserProfile, ProfileError> {
    match store.setting(KEY)? {
        None => Ok(UserProfile::default()),
        // Ne jamais remplacer par un profil vide : la saisie serait perdue.
        Some(json) => serde_json::from_str(&json).map_err(|_| ProfileError::Corrupt),
    }
}

/// Nettoie, vérifie puis enregistre ; rend ce qui a réellement été écrit.
pub fn save(store: &Store, profile: UserProfile) -> Result<UserProfile, ProfileError> {
    let mut p = clean(profile)?;
    // Une validation ne vaut que pour les faits et le texte que la personne a relus.
    let old = load(store)?;
    if old.summary_validated && old.summary == p.summary && facts(&old) != facts(&p) {
        p.summary_validated = false;
    }
    p.summary_validated &= !p.summary.is_empty();
    let json = serde_json::to_string(&p).map_err(|_| ProfileError::Corrupt)?;
    store.set_setting(KEY, &json)?;
    Ok(p)
}

fn facts(p: &UserProfile) -> UserProfile {
    UserProfile {
        summary: String::new(),
        summary_validated: false,
        ..p.clone()
    }
}

fn text(value: &mut String, max: usize, field: &'static str) -> Result<(), ProfileError> {
    *value = value.trim().to_string();
    if value.chars().count() > max {
        return Err(ProfileError::Invalid(field));
    }
    Ok(())
}

fn list(values: &mut Vec<String>, field: &'static str) -> Result<(), ProfileError> {
    for v in values.iter_mut() {
        text(v, SHORT, field)?;
    }
    let mut seen = std::collections::HashSet::new();
    values.retain(|v| !v.is_empty() && seen.insert(v.to_lowercase()));
    if values.len() > ROWS {
        return Err(ProfileError::Invalid(field));
    }
    Ok(())
}

fn month(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 7
        && b[4] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || c.is_ascii_digit())
        && (1950..=2100).contains(&value[..4].parse().unwrap_or(0))
        && (1..=12).contains(&value[5..].parse().unwrap_or(0))
}

fn clean(mut p: UserProfile) -> Result<UserProfile, ProfileError> {
    use ProfileError::Invalid;
    for v in [
        &mut p.name,
        &mut p.country,
        &mut p.city,
        &mut p.language,
        &mut p.status,
        &mut p.mobility,
    ] {
        text(v, SHORT, "general")?;
    }
    list(&mut p.locations, "locations")?;
    list(&mut p.work_modes, "work_modes")?;
    if p.work_modes
        .iter()
        .any(|m| !["remote", "hybrid", "onsite"].contains(&m.as_str()))
    {
        return Err(Invalid("work_modes"));
    }
    for v in [
        &mut p.links.portfolio,
        &mut p.links.linkedin,
        &mut p.links.github,
        &mut p.links.website,
    ] {
        text(v, 500, "links")?;
        if !v.is_empty()
            && !url::Url::parse(v)
                .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
        {
            return Err(Invalid("links"));
        }
    }
    for e in &mut p.education {
        for v in [&mut e.level, &mut e.field, &mut e.school] {
            text(v, SHORT, "education")?;
        }
        if e.year.is_some_and(|y| !(1950..=2100).contains(&y)) {
            return Err(Invalid("education"));
        }
    }
    p.education.retain(|e| *e != Education::default());
    list(&mut p.certifications, "certifications")?;
    list(&mut p.distinctions, "distinctions")?;
    for e in &mut p.experience {
        for v in [&mut e.role, &mut e.employer, &mut e.start, &mut e.end] {
            text(v, SHORT, "experience")?;
        }
        text(&mut e.missions, LONG, "experience")?;
        let bad = [&e.start, &e.end]
            .iter()
            .any(|d| !d.is_empty() && !month(d));
        if bad || (!e.start.is_empty() && !e.end.is_empty() && e.end < e.start) {
            return Err(Invalid("experience"));
        }
    }
    p.experience.retain(|e| *e != Experience::default());
    for s in &mut p.skills {
        text(&mut s.name, SHORT, "skills")?;
        if s.level > 4 {
            return Err(Invalid("skills"));
        }
    }
    p.skills.retain(|s| !s.name.is_empty());
    for l in &mut p.languages {
        text(&mut l.name, SHORT, "languages")?;
        if !["", "A1", "A2", "B1", "B2", "C1", "C2"].contains(&l.cefr.as_str()) {
            return Err(Invalid("languages"));
        }
    }
    p.languages.retain(|l| !l.name.is_empty());
    list(&mut p.goals, "goals")?;
    if p.goals
        .iter()
        .any(|g| !GOALS.iter().any(|(id, ..)| id == g))
    {
        return Err(Invalid("goals"));
    }
    list(&mut p.free_goals, "goals")?;
    let j = &mut p.project;
    for v in [
        &mut j.category,
        &mut j.stage,
        &mut j.need,
        &mut j.currency,
        &mut j.country,
        &mut j.beneficiaries,
        &mut j.legal_status,
        &mut j.schedule,
    ] {
        text(v, SHORT, "project")?;
    }
    text(&mut j.description, LONG, "project")?;
    if matches!((j.min, j.max), (Some(a), Some(b)) if a > b) {
        return Err(Invalid("funding"));
    }
    let o = &mut p.organisation;
    for v in [&mut o.name, &mut o.sector, &mut o.status, &mut o.country] {
        text(v, SHORT, "organisation")?;
    }
    if p.education.len() > ROWS
        || p.experience.len() > ROWS
        || p.skills.len() > ROWS
        || p.languages.len() > ROWS
    {
        return Err(Invalid("rows"));
    }
    text(&mut p.summary, LONG, "summary")?;
    Ok(p)
}

pub fn completeness(p: &UserProfile) -> Completeness {
    let checks = [
        ("country", !p.country.is_empty()),
        ("city", !p.city.is_empty()),
        ("status", !p.status.is_empty()),
        ("work_modes", !p.work_modes.is_empty()),
        ("education", !p.education.is_empty()),
        ("experience", !p.experience.is_empty()),
        ("skills", !p.skills.is_empty()),
        ("languages", !p.languages.is_empty()),
        ("goals", !p.goals.is_empty() || !p.free_goals.is_empty()),
    ];
    let done = checks.iter().filter(|c| c.1).count();
    Completeness {
        percent: (done * 100 / checks.len()) as u32,
        missing: checks.iter().filter(|c| !c.1).map(|c| c.0).collect(),
    }
}

/// Résumé assemblé à partir des seules données saisies (EF-02.11), sans IA.
pub fn summary(p: &UserProfile, english: bool) -> String {
    let join = |parts: &[&str], with: &str| {
        parts
            .iter()
            .filter(|x| !x.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(with)
    };
    let line = |fr: &str, en: &str, items: Vec<String>| {
        let items: Vec<String> = items.into_iter().filter(|x| !x.is_empty()).collect();
        (!items.is_empty()).then(|| {
            let label = if english {
                format!("{en}: ")
            } else {
                format!("{fr} : ")
            };
            label + &items.join(" ; ")
        })
    };
    let place = join(&[&p.city, &p.country], ", ");
    let head = join(&[&p.name, &p.status, &place], " — ");
    let education = p
        .education
        .iter()
        .map(|e| {
            let year = e.year.map(|y| y.to_string()).unwrap_or_default();
            join(&[&e.level, &e.field, &e.school, &year], ", ")
        })
        .collect();
    let experience = p
        .experience
        .iter()
        .map(|e| {
            let now = if english { "present" } else { "en cours" };
            let end = if e.end.is_empty() && !e.start.is_empty() {
                now
            } else {
                &e.end
            };
            let dates = join(&[&e.start, end], " – ");
            join(&[&e.role, &e.employer, &dates], ", ")
        })
        .collect();
    let skills = p.skills.iter().map(|s| s.name.clone()).collect();
    let languages = p
        .languages
        .iter()
        .map(|l| join(&[&l.name, &l.cefr], " "))
        .collect();
    let goals = GOALS
        .iter()
        .filter(|g| p.goals.iter().any(|x| x == g.0))
        .map(|g| if english { g.2 } else { g.1 }.to_string())
        .chain(p.free_goals.clone())
        .collect();
    [
        (!head.is_empty()).then_some(head),
        line("Formation", "Education", education),
        line("Expérience", "Experience", experience),
        line("Compétences", "Skills", skills),
        line("Langues", "Languages", languages),
        line("Objectifs", "Goals", goals),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("\n")
}
