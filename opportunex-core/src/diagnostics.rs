//! Rapport technique pour le support (EF-18.12) : aucun texte d'annonce, de profil ou de note.
use crate::{
    audit::redact,
    privacy,
    store::Store,
    veille::{self, VeilleError},
};

fn host(address: &str) -> String {
    url::Url::parse(address)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default()
}

pub fn report(store: &Store, version: &str, system: &str, now: u64) -> Result<String, VeilleError> {
    let sources = veille::sources(store)?;
    let notices = veille::open_items(store, now)?.len();
    let mut out = format!(
        "Opportunex {version}\nSystème : {system}\nDate : {}\nSources : {}\nAnnonces ouvertes : {notices}\nJournal intact : {}\n\nLectures de sites (les plus récentes d'abord)\n",
        veille::date(now),
        sources.len(),
        if privacy::log(store)?.intact { "oui" } else { "non" },
    );
    for source in sources {
        for r in veille::readings(store, source.id)?.into_iter().take(5) {
            out.push_str(&format!(
                "{} {} : {}, {} annonce(s){}\n",
                veille::date(r.at as u64),
                redact(&host(&source.url)),
                r.code.as_deref().unwrap_or("lu"),
                r.found,
                r.ms.map(|ms| format!(", {ms} ms")).unwrap_or_default(),
            ));
        }
    }
    Ok(out)
}
