//! Jeux de données livrés avec l'application, sous CC BY-SA 4.0.
use crate::text::words;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Project {
    pub title: String,
    pub skills: Vec<String>,
}
#[derive(Debug, Clone)]
pub struct Job {
    pub id: String,
    pub name: String,
    pub name_en: String,
    pub family: String,
    pub skills: Vec<String>,
    pub projects: Vec<Project>,
}
#[derive(Debug, Clone)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub category: String,
    pub zone: String,
    pub access: String,
    pub url: String,
    pub state: String,
    pub note: String,
}
pub struct Data {
    pub jobs: Vec<Job>,
    pub sources: Vec<Source>,
    lexicon: HashMap<Vec<String>, String>,
    longest: usize,
}

const JOBS: &str = include_str!("../../data/metiers.tsv");
const SYNONYMS: &str = include_str!("../../data/synonymes.tsv");
const SOURCES: &str = include_str!("../../data/sources.tsv");

fn rows<const N: usize>(t: &str) -> Result<Vec<[&str; N]>, String> {
    t.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            l.split('|')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| format!("ligne invalide : {l}"))
        })
        .collect()
}
fn list(s: &str, sep: char) -> Vec<String> {
    s.split(sep)
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

impl Data {
    pub fn load() -> Result<Self, String> {
        let mut jobs = vec![];
        for [id, name, en, family, skills, projects] in rows::<6>(JOBS)? {
            let skills = list(skills, ';');
            let projects = projects
                .split(';')
                .map(|p| {
                    p.split_once('>')
                        .map(|(t, s)| Project {
                            title: t.into(),
                            skills: list(s, ','),
                        })
                        .ok_or(format!("projet invalide : {p}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            if projects
                .iter()
                .flat_map(|p| &p.skills)
                .any(|s| !skills.contains(s))
            {
                return Err(format!("compétence inconnue : {id}"));
            }
            jobs.push(Job {
                id: id.into(),
                name: name.into(),
                name_en: en.into(),
                family: family.into(),
                skills,
                projects,
            });
        }
        let sources: Vec<Source> = rows::<8>(SOURCES)?
            .into_iter()
            .map(
                |[id, name, category, zone, access, url, state, note]| Source {
                    id: id.into(),
                    name: name.into(),
                    category: category.into(),
                    zone: zone.into(),
                    access: access.into(),
                    url: url.into(),
                    state: state.into(),
                    note: note.into(),
                },
            )
            .collect();
        for s in &sources {
            crate::net::check_url(&s.url).map_err(|e| format!("{} : {e}", s.id))?;
        }
        let mut lexicon = HashMap::new();
        for s in jobs.iter().flat_map(|j| &j.skills) {
            lexicon.insert(words(s), s.clone());
        }
        for [name, all] in rows::<2>(SYNONYMS)? {
            if !lexicon.contains_key(&words(name)) {
                return Err(format!("synonyme sans compétence : {name}"));
            }
            for w in all.split(';') {
                lexicon.insert(words(w), name.to_string());
            }
        }
        let longest = lexicon.keys().map(Vec::len).max().unwrap_or(1);
        Ok(Data {
            jobs,
            sources,
            lexicon,
            longest,
        })
    }
    pub fn skill_count(&self) -> usize {
        self.lexicon
            .values()
            .collect::<std::collections::HashSet<_>>()
            .len()
    }
    /// Repère les compétences d'un texte ; l'expression la plus longue gagne.
    pub fn skills_in(&self, text: &str) -> Vec<String> {
        let w = words(text);
        let (mut i, mut out) = (0, vec![]);
        while i < w.len() {
            let hit = (1..=self.longest.min(w.len() - i))
                .rev()
                .find_map(|n| self.lexicon.get(&w[i..i + n]).map(|s| (n, s)));
            match hit {
                Some((n, s)) => {
                    if !out.contains(s) {
                        out.push(s.clone())
                    }
                    i += n
                }
                None => i += 1,
            }
        }
        out
    }
}
