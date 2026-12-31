use crate::text::fold;
use serde::Serialize;

#[derive(Debug, Clone, Default)]
pub struct Profile {
    pub skills: Vec<String>,
    pub level: u8,
    pub years: u8,
    pub country: String,
    pub languages: Vec<String>,
    pub goals: Vec<String>,
}
#[derive(Debug, Clone, Default)]
pub struct Offer {
    pub skills: Vec<String>,
    pub level: Option<u8>,
    pub years: Option<u8>,
    pub countries: Vec<String>,
    pub remote: bool,
    pub languages: Vec<String>,
    pub category: String,
    pub days_left: Option<i64>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Eligibility {
    Compatible,
    AVerifier,
    CritereNonRempli,
}
#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub criterion: &'static str,
    pub weight: u32,
    pub percent: Option<u32>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Match {
    pub score: u32,
    pub lines: Vec<Line>,
    pub missing: Vec<String>,
    pub eligibility: Eligibility,
}

/// Poids des critères, dans l'ordre des lignes : compétences, formation, expérience, lieu,
/// langues, objectifs.
pub type Weights = [u32; 6];
pub const WEIGHTS: Weights = [30, 20, 15, 15, 10, 10];

/// Recalcule le score avec les poids choisis ; une annonce expirée reste à zéro.
pub fn reweigh(m: &mut Match, weights: &Weights, expired: bool) {
    for (line, &weight) in m.lines.iter_mut().zip(weights) {
        line.weight = weight;
    }
    m.score = total(&m.lines, expired);
}

fn total(lines: &[Line], expired: bool) -> u32 {
    let known = |l: &Line| l.percent.map(|v| (v, l.weight));
    let w: u32 = lines.iter().filter_map(known).map(|(_, w)| w).sum();
    let sum: u32 = lines.iter().filter_map(known).map(|(v, w)| v * w).sum();
    if w == 0 || expired {
        0
    } else {
        (sum + w / 2) / w
    }
}

/// Un critère non publié est retiré du calcul ; il n'est jamais deviné.
pub fn compare(p: &Profile, o: &Offer) -> Match {
    let set = |v: &[String]| v.iter().map(|x| fold(x)).collect::<Vec<_>>();
    let (ps, os, pl, ol) = (
        set(&p.skills),
        set(&o.skills),
        set(&p.languages),
        set(&o.languages),
    );
    let share = |have: &[String], need: &[String]| {
        (!need.is_empty())
            .then(|| (need.iter().filter(|x| have.contains(x)).count() * 100 / need.len()) as u32)
    };
    let ratio = |have: u8, need: Option<u8>| {
        need.map(|n| {
            if n == 0 {
                100
            } else {
                (have as u32 * 100 / n as u32).min(100)
            }
        })
    };
    let place = (!o.countries.is_empty() || o.remote).then(|| {
        if o.remote || o.countries.contains(&p.country) {
            100
        } else {
            0
        }
    });
    let lines = vec![
        Line {
            criterion: "Compétences",
            weight: 30,
            percent: share(&ps, &os),
        },
        Line {
            criterion: "Formation",
            weight: 20,
            percent: ratio(p.level, o.level),
        },
        Line {
            criterion: "Expérience",
            weight: 15,
            percent: ratio(p.years, o.years),
        },
        Line {
            criterion: "Lieu",
            weight: 15,
            percent: place,
        },
        Line {
            criterion: "Langues",
            weight: 10,
            percent: share(&pl, &ol),
        },
        Line {
            criterion: "Objectifs",
            weight: 10,
            percent: (!p.goals.is_empty() && !o.category.is_empty()).then(|| {
                if p.goals.contains(&o.category) {
                    100
                } else {
                    0
                }
            }),
        },
    ];
    let expired = o.days_left.is_some_and(|d| d < 0);
    let score = total(&lines, expired);
    let mut missing: Vec<String> = os.iter().filter(|x| !ps.contains(x)).cloned().collect();
    missing.extend(
        ol.iter()
            .filter(|x| !pl.contains(x))
            .map(|x| format!("langue : {x}")),
    );
    let hard_fail = expired
        || o.level.is_some_and(|l| p.level < l)
        || o.years.is_some_and(|y| p.years < y)
        || place == Some(0);
    let unknown =
        o.level.is_none() || o.years.is_none() || place.is_none() || o.days_left.is_none();
    let eligibility = if hard_fail {
        Eligibility::CritereNonRempli
    } else if unknown || !missing.is_empty() {
        Eligibility::AVerifier
    } else {
        Eligibility::Compatible
    };
    Match {
        score,
        lines,
        missing,
        eligibility,
    }
}
