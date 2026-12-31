//! CV principal (EF-03) : le dernier CV jugé exploitable. Ses compétences écrites servent à la
//! recherche ; le profil, lui, ne change que par ce que la personne coche.
use crate::{
    data::Data,
    import::Proposal,
    profile::{Skill, UserProfile},
    store::Store,
    text::fold,
};
use serde::{Deserialize, Serialize};

const KEY: &str = "main_cv";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MainCv {
    pub name: String,
    pub added_at: i64,
    pub skills: Vec<String>,
}

/// Un CV exploitable dit ce que la personne a fait ou étudié, et au moins trois compétences.
pub fn good(p: &Proposal) -> bool {
    (!p.experience.is_empty() || !p.education.is_empty()) && p.skills.len() >= 3
}

pub fn get(store: &Store) -> rusqlite::Result<Option<MainCv>> {
    Ok(store
        .setting(KEY)?
        .and_then(|j| serde_json::from_str(&j).ok()))
}

/// Retient ce CV. Seules les compétences reconnues ou listées dans son texte sont gardées.
pub fn set(
    store: &Store,
    data: &Data,
    name: &str,
    text: &str,
    p: &Proposal,
    now: u64,
) -> rusqlite::Result<MainCv> {
    let mut skills = data.skills_in(text);
    for s in &p.skills {
        if !skills.iter().any(|k| fold(k) == fold(&s.value.name)) {
            skills.push(s.value.name.clone());
        }
    }
    skills.truncate(60);
    let cv = MainCv {
        name: name.chars().take(200).collect(),
        added_at: now as i64,
        skills,
    };
    let json = serde_json::to_string(&cv).unwrap_or_default();
    store.set_setting(KEY, &json)?;
    Ok(cv)
}

pub fn clear(store: &Store) -> rusqlite::Result<()> {
    store.set_setting(KEY, "")
}

/// Le profil tel que la recherche le voit : ses compétences et celles du CV principal.
pub fn search_profile(store: &Store, mut profile: UserProfile) -> rusqlite::Result<UserProfile> {
    if let Some(cv) = get(store)? {
        for name in cv.skills {
            if !profile.skills.iter().any(|s| fold(&s.name) == fold(&name)) {
                profile.skills.push(Skill {
                    name,
                    ..Skill::default()
                });
            }
        }
    }
    Ok(profile)
}
