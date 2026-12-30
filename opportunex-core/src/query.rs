use crate::text::{fold, words};
use serde::Serialize;

#[derive(Debug, Default, PartialEq, Clone, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Filters {
    pub category: Option<String>,
    pub level: Option<String>,
    pub funding: Option<String>,
    pub audience: Option<String>,
    pub remote: bool,
    pub countries: Vec<String>,
    pub keywords: Vec<String>,
}
const CATEGORIES: &[(&str, &[&str])] = &[
    (
        "bourse",
        &[
            "bourse",
            "bourses",
            "scholarship",
            "scholarships",
            "fellowship",
        ],
    ),
    ("stage", &["stage", "stages", "internship", "internships"]),
    ("concours", &["concours", "competition", "prix"]),
    (
        "marche_public",
        &[
            "marche",
            "marches",
            "tender",
            "tenders",
            "appel d'offres",
            "appels d'offres",
        ],
    ),
    (
        "subvention",
        &[
            "subvention",
            "subventions",
            "grant",
            "grants",
            "appel a projets",
            "appels a projets",
        ],
    ),
    (
        "formation",
        &["formation", "formations", "training", "course"],
    ),
    (
        "aide_sociale",
        &["aide sociale", "allocation", "assistance"],
    ),
    (
        "emploi",
        &[
            "emploi",
            "emplois",
            "job",
            "jobs",
            "poste",
            "travail",
            "recrutement",
        ],
    ),
];
const LEVELS: &[(&str, &[&str])] = &[
    ("doctorat", &["doctorat", "phd", "these"]),
    ("master", &["master", "masters", "maitrise"]),
    ("licence", &["licence", "bachelor"]),
    ("secondaire", &["bac", "baccalaureat", "probatoire", "gce"]),
    ("sans_diplome", &["sans diplome", "no degree"]),
];
const COUNTRIES: &[(&str, &[&str])] = &[
    (
        "CM",
        &["cameroun", "cameroon", "camerounais", "camerounaise"],
    ),
    ("FR", &["france", "francais"]),
    ("CA", &["canada"]),
    ("GA", &["gabon"]),
    ("TD", &["tchad", "chad"]),
    ("CI", &["cote d'ivoire", "ivory coast"]),
    ("SN", &["senegal"]),
    ("DE", &["allemagne", "germany"]),
    ("BE", &["belgique", "belgium"]),
];
const STOP: &[&str] = &[
    "de",
    "des",
    "du",
    "en",
    "le",
    "la",
    "les",
    "pour",
    "a",
    "au",
    "aux",
    "un",
    "une",
    "et",
    "je",
    "cherche",
    "in",
    "for",
    "the",
    "of",
    "and",
    "dans",
    "avec",
    "l",
    "d",
    "entierement",
    "fully",
    "financee",
    "financees",
    "finance",
    "finances",
    "funded",
    "etudiants",
    "etudiant",
    "students",
    "internationaux",
    "international",
    "distance",
    "teletravail",
    "remote",
    "diplome",
    "sans",
];

fn has(text: &str, term: &str) -> bool {
    let pad = |s: &str| format!(" {} ", words(s).join(" "));
    pad(text).contains(&pad(term))
}
fn pick(text: &str, table: &[(&str, &[&str])]) -> Option<String> {
    table
        .iter()
        .find(|(_, t)| t.iter().any(|w| has(text, w)))
        .map(|(c, _)| c.to_string())
}
/// La seule catégorie, sans le reste de l'interprétation.
pub fn category(text: &str) -> Option<String> {
    pick(&fold(text), CATEGORIES)
}
/// Interprétation sans IA : l'utilisateur voit et corrige toujours ces filtres.
pub fn interpret(text: &str) -> Filters {
    let t = fold(text);
    let countries: Vec<String> = COUNTRIES
        .iter()
        .filter(|(_, n)| n.iter().any(|w| has(&t, w)))
        .map(|(c, _)| c.to_string())
        .collect();
    // Calculé une fois : l'interprétation sert à chaque annonce.
    static KNOWN: std::sync::OnceLock<std::collections::HashSet<String>> =
        std::sync::OnceLock::new();
    let known = KNOWN.get_or_init(|| {
        CATEGORIES
            .iter()
            .chain(LEVELS)
            .chain(COUNTRIES)
            .flat_map(|(_, v)| v.iter())
            .flat_map(|w| words(w))
            .collect()
    });
    let mut keywords: Vec<String> = vec![];
    for w in words(&t) {
        if w.len() > 2
            && !STOP.contains(&w.as_str())
            && !known.contains(&w)
            && !keywords.contains(&w)
        {
            keywords.push(w);
        }
    }
    Filters {
        category: pick(&t, CATEGORIES),
        level: pick(&t, LEVELS),
        funding: [
            "entierement financee",
            "entierement financees",
            "entierement finance",
            "fully funded",
        ]
        .iter()
        .any(|w| has(&t, w))
        .then(|| "integral".into()),
        audience: ["internationaux", "international"]
            .iter()
            .any(|w| has(&t, w))
            .then(|| "international".into()),
        remote: ["a distance", "teletravail", "remote"]
            .iter()
            .any(|w| has(&t, w)),
        countries,
        keywords,
    }
}
