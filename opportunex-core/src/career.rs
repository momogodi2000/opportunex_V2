use crate::{
    data::{Data, Job, Project},
    text::fold,
};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Debug, Clone, Default)]
pub struct Beginner {
    pub skills: Vec<String>,
    pub interests: Vec<String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Path {
    pub job: String,
    pub score: u32,
    pub have: Vec<String>,
    pub missing: Vec<String>,
}

/// 70 points pour les compétences, 30 pour les familles de métiers aimées.
pub fn orient(d: &Data, b: &Beginner, limit: usize) -> Vec<Path> {
    let skills: HashSet<String> = b.skills.iter().map(|s| fold(s)).collect();
    let likes: HashSet<String> = b.interests.iter().map(|s| fold(s)).collect();
    // Une compétence présente dans peu de métiers oriente mieux qu'une compétence générale.
    let rarity = |s: &str| {
        1.0 / (d
            .jobs
            .iter()
            .filter(|j| j.skills.iter().any(|x| x == s))
            .count()
            .max(1) as f64)
            .sqrt()
    };
    let mut v: Vec<Path> = d
        .jobs
        .iter()
        .map(|j| {
            let (have, missing): (Vec<String>, Vec<String>) = j
                .skills
                .iter()
                .cloned()
                .partition(|s| skills.contains(&fold(s)));
            let part = have.iter().map(|s| rarity(s)).sum::<f64>()
                / j.skills.iter().map(|s| rarity(s)).sum::<f64>();
            let like = if likes.contains(&fold(&j.family)) {
                30.0
            } else {
                0.0
            };
            Path {
                job: j.id.clone(),
                score: (70.0 * part + like).round() as u32,
                have,
                missing,
            }
        })
        .filter(|p| p.score > 0)
        .collect();
    v.sort_by(|a, b| b.score.cmp(&a.score).then(a.job.cmp(&b.job)));
    v.truncate(limit);
    v
}
/// Choisit à chaque tour le projet qui couvre le plus de compétences manquantes.
pub fn projects<'a>(job: &'a Job, missing: &[String]) -> Vec<&'a Project> {
    let mut left: HashSet<&String> = missing.iter().collect();
    let mut out = vec![];
    while let Some(p) = job
        .projects
        .iter()
        .filter(|p| !out.iter().any(|x: &&Project| x.title == p.title))
        .max_by_key(|p| p.skills.iter().filter(|s| left.contains(s)).count())
    {
        if !p.skills.iter().any(|s| left.contains(s)) {
            break;
        }
        for s in &p.skills {
            left.remove(s);
        }
        out.push(p);
    }
    out
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    pub week: u32,
    pub task: String,
}
/// Parcours de départ : deux semaines par projet, puis CV, relecture et candidatures.
pub fn plan(job: &Job, missing: &[String], hours_per_week: u32) -> Vec<Step> {
    let span = if hours_per_week >= 10 { 2 } else { 4 };
    let mut out = vec![Step {
        week: 1,
        task: "Remplir le profil avec des faits vérifiables".into(),
    }];
    let mut w = 1;
    for p in projects(job, missing) {
        out.push(Step {
            week: w,
            task: format!("Réaliser : {}", p.title),
        });
        w += span;
        out.push(Step {
            week: w - 1,
            task: format!("Publier une preuve : {}", p.title),
        });
    }
    for t in [
        "Générer et relire le CV",
        "Faire un entretien d'essai",
        "Chercher des stages et préparer cinq candidatures ciblées",
    ] {
        out.push(Step {
            week: w,
            task: t.into(),
        });
    }
    out
}
