//! Liens publics du profil : compétences proposées d'après GitHub et le site de la personne.
//! Les réseaux sociaux ne sont pas lus : leurs conditions interdisent la lecture automatique.
use crate::{data::Data, profile::UserProfile, text::fold, veille};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggested {
    pub skill: String,
    /// Adresse où la compétence a été lue.
    pub source: String,
}

/// Nom de compte d'une adresse `github.com/nom` ; rien d'autre n'est accepté.
pub fn github_user(address: &str) -> Option<String> {
    let url = url::Url::parse(address.trim()).ok()?;
    if !matches!(url.host_str(), Some("github.com" | "www.github.com")) {
        return None;
    }
    let user = url.path_segments()?.next()?;
    let valid = !user.is_empty()
        && user.len() <= 39
        && user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    valid.then(|| user.to_string())
}

/// Adresses à lire pour ce profil : l'API publique de GitHub, puis les pages personnelles.
pub fn addresses(p: &UserProfile) -> Vec<String> {
    let mut out = vec![];
    if let Some(user) = github_user(&p.links.github) {
        out.push(format!(
            "https://api.github.com/users/{user}/repos?per_page=100&sort=pushed"
        ));
    }
    for page in [&p.links.portfolio, &p.links.website] {
        if !page.trim().is_empty() && !out.contains(page) {
            out.push(page.trim().to_string());
        }
    }
    out
}

/// Langages et sujets des dépôts publics qui ne sont pas des copies.
fn repositories(json: &str) -> Vec<String> {
    let repos: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    let mut out: Vec<String> = vec![];
    for repo in repos.iter().filter(|r| r["fork"] != true) {
        let topics = repo["topics"].as_array().into_iter().flatten();
        for name in std::iter::once(&repo["language"])
            .chain(topics)
            .filter_map(|v| v.as_str())
        {
            if !out.iter().any(|x| fold(x) == fold(name)) && name.len() <= 40 {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Propositions tirées d'une page lue, sans celles que le profil contient déjà.
pub fn suggest(
    data: &Data,
    profile: &UserProfile,
    address: &str,
    body: &str,
    found: &mut Vec<Suggested>,
) {
    let names = if address.starts_with("https://api.github.com/") {
        repositories(body)
    } else {
        data.skills_in(&veille::plain(body))
    };
    for skill in names {
        let known = profile.skills.iter().any(|s| fold(&s.name) == fold(&skill))
            || found.iter().any(|s| fold(&s.skill) == fold(&skill));
        if !known && found.len() < 40 {
            found.push(Suggested {
                skill,
                source: address.to_string(),
            });
        }
    }
}
