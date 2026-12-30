//! Analyse d'une annonce, comparaison et statistiques, sans réseau ni IA.
//! L'analyse cite les phrases de l'annonce ; elle ne reformule et ne devine rien.
use crate::{
    data::Data,
    extract,
    profile::UserProfile,
    records,
    scam::Level,
    store::Store,
    text::fold,
    vaultdocs,
    veille::{self, VeilleError},
};
use serde::Serialize;
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, VeilleError>;

/// Pièces reconnues : (catégorie du coffre, mots qui l'annoncent).
const PIECES: [(&str, &[&str]); 9] = [
    ("cv", &["curriculum", " cv", "resume"]),
    (
        "letter",
        &[
            "lettre de motivation",
            "motivation letter",
            "cover letter",
            "lettre de candidature",
            "demande timbree",
        ],
    ),
    (
        "transcript",
        &["releve de notes", "releves de notes", "transcript"],
    ),
    (
        "diploma",
        &[
            "copie du diplome",
            "copies des diplomes",
            "copie certifiee",
            "degree certificate",
            "diploma",
            "attestation de reussite",
        ],
    ),
    (
        "identity",
        &[
            "passeport",
            "passport",
            "carte nationale d'identite",
            "carte d'identite",
            "national id",
            "acte de naissance",
            "birth certificate",
        ],
    ),
    (
        "reference",
        &[
            "lettre de recommandation",
            "lettres de recommandation",
            "recommendation letter",
            "reference letter",
            "references",
        ],
    ),
    ("portfolio", &["portfolio"]),
    (
        "research",
        &["projet de recherche", "research proposal", "publications"],
    ),
    (
        "plan",
        &[
            "business plan",
            "plan d'affaires",
            "budget previsionnel",
            "note conceptuelle",
            "concept note",
            "proposition technique",
            "technical proposal",
        ],
    ),
];

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Analysis {
    pub deadline: Option<String>,
    /// Phrases citées de l'annonce.
    pub eligibility: Vec<String>,
    pub benefits: Vec<String>,
    pub procedure: Vec<String>,
    pub contacts: Vec<String>,
    /// Pièces demandées : catégorie du coffre et phrase qui la demande.
    pub documents: Vec<Piece>,
    /// Rubriques que l'annonce ne précise pas.
    pub missing: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Piece {
    pub category: &'static str,
    pub source: String,
}

fn sentences(text: &str) -> Vec<&str> {
    text.split(['\n', '•'])
        .flat_map(|l| l.split(". "))
        .map(|s| s.trim().trim_start_matches(['-', '*', '–']).trim())
        .filter(|s| s.len() > 3)
        .collect()
}

fn quote(found: &mut Vec<String>, sentence: &str) {
    let q: String = sentence.chars().take(300).collect();
    if found.len() < 8 && !found.contains(&q) {
        found.push(q);
    }
}

pub fn analyze(title: &str, body: &str) -> Analysis {
    const ELIGIBILITY: [&str; 17] = [
        "eligib",
        "admissible",
        "candidat",
        "applicants must",
        "you must",
        "requirement",
        "qualification",
        "titulaire",
        "holder of",
        "years of experience",
        "ans d'experience",
        "annees d'experience",
        "age",
        "ages de",
        "nationality",
        "nationalite",
        "ouvert aux",
    ];
    const BENEFITS: [&str; 16] = [
        "allocation",
        "stipend",
        "salaire",
        "salary",
        "remuneration",
        "indemnite",
        "bourse couvre",
        "covers",
        "prise en charge",
        "tuition",
        "frais de scolarite",
        "fully funded",
        "financement",
        "prix de",
        "prize",
        "grant of",
    ];
    const PROCEDURE: [&str; 11] = [
        "postuler",
        "postulez",
        "soumettre",
        "soumettez",
        "deposer",
        "apply",
        "submit",
        "envoyer",
        "envoyez",
        "inscription",
        "online application",
    ];
    let mut a = Analysis {
        deadline: extract::deadline(&format!("{title}. {body}")).value,
        ..Analysis::default()
    };
    for s in sentences(body) {
        let f = format!(" {} ", fold(s));
        // « age » seul apparaît dans « stage » ou « message » : il faut le mot entier.
        if ELIGIBILITY.iter().any(|w| {
            if *w == "age" {
                f.contains(" age ")
            } else {
                f.contains(w)
            }
        }) {
            quote(&mut a.eligibility, s);
        }
        let money = s.chars().any(|c| c.is_ascii_digit())
            && ["fcfa", "xaf", "eur", "usd", "€", "$", "£"]
                .iter()
                .any(|c| f.contains(c));
        if money || BENEFITS.iter().any(|w| f.contains(w)) {
            quote(&mut a.benefits, s);
        }
        if PROCEDURE.iter().any(|w| f.contains(w)) {
            quote(&mut a.procedure, s);
        }
        for (category, words) in PIECES {
            if words.iter().any(|w| f.contains(w))
                && !a.documents.iter().any(|d| d.category == category)
            {
                a.documents.push(Piece {
                    category,
                    source: s.chars().take(300).collect(),
                });
            }
        }
        for word in s.split_whitespace() {
            let w = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '/');
            let mail = w
                .split_once('@')
                .is_some_and(|(x, y)| !x.is_empty() && y.contains('.'));
            if mail || w.starts_with("http://") || w.starts_with("https://") {
                quote(&mut a.contacts, w);
            }
        }
    }
    for (name, empty) in [
        ("deadline", a.deadline.is_none()),
        ("eligibility", a.eligibility.is_empty()),
        ("benefits", a.benefits.is_empty()),
        ("documents", a.documents.is_empty()),
        ("procedure", a.procedure.is_empty()),
        ("contacts", a.contacts.is_empty()),
    ] {
        if empty {
            a.missing.push(name);
        }
    }
    a
}

#[derive(Debug, Serialize)]
pub struct Checked {
    #[serde(flatten)]
    pub piece: Piece,
    /// Un document non expiré de cette catégorie est dans le coffre.
    pub held: bool,
}

pub fn checklist(store: &Store, analysis: &Analysis, now: u64) -> Result<Vec<Checked>> {
    let today = veille::date(now);
    let held = vaultdocs::list(store, "")?;
    Ok(analysis
        .documents
        .iter()
        .map(|piece| Checked {
            held: held.iter().any(|d| {
                d.category == piece.category && d.expires.as_ref().is_none_or(|e| *e >= today)
            }),
            piece: piece.clone(),
        })
        .collect())
}

/// Crée une tâche par pièce demandée, liée à l'annonce ; rien n'est créé deux fois.
pub fn plan_documents(store: &Store, opportunity: i64, titles: &[String], now: u64) -> Result<u32> {
    let item = veille::item(store, opportunity, now)?;
    let existing = records::list(store, "task", "")?;
    let mut made = 0;
    for title in titles.iter().take(20) {
        let title: String = title.chars().take(200).collect();
        if existing
            .iter()
            .any(|r| r.opportunity_id == Some(opportunity) && r.title == title)
        {
            continue;
        }
        let mut record = records::Record {
            kind: "task".into(),
            title,
            opportunity_id: Some(opportunity),
            ..Default::default()
        };
        if let Some(limit) = &item.deadline {
            record.values.insert("due".into(), limit.clone());
        }
        records::save(store, record, now)?;
        made += 1;
    }
    Ok(made)
}

#[derive(Debug, Serialize)]
pub struct Column {
    pub id: i64,
    pub title: String,
    pub organisation: String,
    pub category: Option<String>,
    pub deadline: Option<String>,
    pub days_left: Option<i64>,
    pub score: u32,
    pub missing_skills: Vec<String>,
    pub risk: Level,
    pub documents_needed: usize,
    pub documents_held: usize,
    pub benefits: Vec<String>,
    pub eligibility: Vec<String>,
}

/// Deux à cinq annonces côte à côte, de la plus adaptée à la moins adaptée.
pub fn compare(
    store: &Store,
    data: &Data,
    profile: &UserProfile,
    ids: &[i64],
    now: u64,
) -> Result<Vec<Column>> {
    if !(2..=5).contains(&ids.len()) {
        return Err(VeilleError::Invalid);
    }
    let mut out = vec![];
    for &id in ids {
        let item = veille::item(store, id, now)?;
        let fit = veille::evaluate_for(store, data, profile, &item, now)?;
        let analysis = analyze(&item.title, &item.body);
        let pieces = checklist(store, &analysis, now)?;
        let text = format!("{} {}", item.title, item.body);
        out.push(Column {
            id,
            risk: veille::check_message(data, &text, Some(&item.url)).level,
            score: fit.score,
            missing_skills: fit.missing,
            documents_needed: pieces.len(),
            documents_held: pieces.iter().filter(|p| p.held).count(),
            benefits: analysis.benefits,
            eligibility: analysis.eligibility,
            title: item.title,
            organisation: item.organisation,
            category: item.category,
            deadline: item.deadline,
            days_left: item.days_left,
        });
    }
    out.sort_by(|a, b| b.score.cmp(&a.score).then(a.id.cmp(&b.id)));
    Ok(out)
}

#[derive(Debug, Default, Serialize)]
pub struct Stats {
    pub notices: u32,
    pub open_notices: u32,
    pub closing_30_days: u32,
    pub by_category: Vec<(String, u32)>,
    pub by_organisation: Vec<(String, u32)>,
    /// Mois de première lecture `AAAA-MM`.
    pub by_month: Vec<(String, u32)>,
    pub by_status: Vec<(String, u32)>,
    pub sent: u32,
    pub interviews: u32,
    pub accepted: u32,
    pub refused: u32,
    /// Part des réponses favorables parmi les réponses reçues ; absente sans réponse.
    pub success_percent: Option<u32>,
    pub expenses: Vec<(String, f64)>,
}

fn ranked(counts: BTreeMap<String, u32>, top: usize) -> Vec<(String, u32)> {
    let mut v: Vec<_> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(top);
    v
}

/// Calculées uniquement sur les annonces et le suivi enregistrés sur cet appareil.
pub fn stats(store: &Store, now: u64) -> Result<Stats> {
    let ids: Vec<i64> = store
        .c
        .prepare("SELECT id FROM opportunity")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut s = Stats::default();
    let (mut categories, mut organisations, mut months, mut statuses) = (
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
    );
    for id in ids {
        let item = veille::item(store, id, now)?;
        s.notices += 1;
        s.open_notices += u32::from(!item.expired);
        s.closing_30_days += u32::from(item.days_left.is_some_and(|d| (0..=30).contains(&d)));
        *categories
            .entry(item.category.unwrap_or_default())
            .or_insert(0) += 1;
        if !item.organisation.is_empty() {
            *organisations.entry(item.organisation).or_insert(0) += 1;
        }
        *months
            .entry(veille::date(item.checked_at.max(0) as u64)[..7].to_string())
            .or_insert(0) += 1;
        if let Some(status) = item.tracked {
            let name = format!("{status:?}");
            s.sent += u32::from(matches!(
                name.as_str(),
                "Soumise" | "Entretien" | "Acceptee" | "Refusee"
            ));
            s.interviews += u32::from(name == "Entretien");
            s.accepted += u32::from(name == "Acceptee");
            s.refused += u32::from(name == "Refusee");
            *statuses.entry(name).or_insert(0) += 1;
        }
    }
    let answers = s.accepted + s.refused;
    s.success_percent = (answers > 0).then(|| s.accepted * 100 / answers);
    s.by_category = ranked(categories, 12);
    s.by_organisation = ranked(organisations, 10);
    s.by_month = months.into_iter().collect();
    s.by_status = ranked(statuses, 12);
    let mut spent: BTreeMap<String, f64> = BTreeMap::new();
    for r in records::list(store, "expense", "")? {
        let currency = match r.get("currency") {
            "" => "XAF",
            c => c,
        };
        *spent.entry(currency.to_string()).or_default() += r.get("amount").parse().unwrap_or(0.0);
    }
    s.expenses = spent.into_iter().collect();
    Ok(s)
}
