use crate::text::words;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use url::Url;

/// Retire les paramètres de suivi pour reconnaître deux adresses identiques.
pub fn canonical_url(s: &str) -> Option<String> {
    let mut u = Url::parse(s).ok()?;
    let host = u.host_str()?.trim_start_matches("www.").to_string();
    u.set_host(Some(&host)).ok()?;
    u.set_fragment(None);
    let mut q: Vec<(String, String)> = u
        .query_pairs()
        .into_owned()
        .filter(|(k, _)| {
            !(k.starts_with("utm_")
                || matches!(
                    k.as_str(),
                    "fbclid" | "gclid" | "mc_cid" | "mc_eid" | "igshid"
                ))
        })
        .collect();
    q.sort();
    u.set_query(None);
    if !q.is_empty() {
        u.query_pairs_mut().extend_pairs(q);
    }
    let path = u.path().trim_end_matches('/').to_string();
    u.set_path(&path);
    if u.scheme() == "http" {
        u.set_scheme("https").ok()?;
    }
    Some(u.to_string())
}

pub fn fingerprint(title: &str, organisation: &str, deadline: Option<&str>) -> String {
    let base = format!(
        "{}|{}|{}",
        words(title).join(" "),
        words(organisation).join(" "),
        deadline.unwrap_or("?")
    );
    hex::encode(Sha256::digest(base.as_bytes()))
}

pub fn similarity(a: &str, b: &str) -> f32 {
    let (a, b): (HashSet<_>, HashSet<_>) = (
        words(a).into_iter().collect(),
        words(b).into_iter().collect(),
    );
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    a.intersection(&b).count() as f32 / a.union(&b).count() as f32
}

#[derive(Debug, Clone)]
pub struct Notice {
    pub url: String,
    pub title: String,
    pub organisation: String,
    pub deadline: Option<String>,
    pub official: bool,
}
/// Groupe les annonces identiques ; l'éditeur d'origine passe en premier.
pub fn group(notices: &[Notice]) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = vec![];
    for (i, n) in notices.iter().enumerate() {
        let hit = groups
            .iter()
            .position(|g| g.iter().any(|&j| same(n, &notices[j])));
        match hit {
            Some(g) => groups[g].push(i),
            None => groups.push(vec![i]),
        }
    }
    for g in &mut groups {
        g.sort_by_key(|&i| !notices[i].official);
    }
    groups
}
fn same(a: &Notice, b: &Notice) -> bool {
    if canonical_url(&a.url).is_some() && canonical_url(&a.url) == canonical_url(&b.url) {
        return true;
    }
    if words(&a.organisation) != words(&b.organisation) || a.deadline != b.deadline {
        return false;
    }
    fingerprint(&a.title, &a.organisation, a.deadline.as_deref())
        == fingerprint(&b.title, &b.organisation, b.deadline.as_deref())
        || (a.deadline.is_some() && similarity(&a.title, &b.title) >= 0.8)
}
