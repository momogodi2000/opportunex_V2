//! Résumé d'une longue annonce en cinq lignes au plus (EF-07.05) : des phrases du texte,
//! reprises telles quelles, dans leur ordre. Rien n'est réécrit ni deviné.
use crate::text::fold;

/// En dessous, l'annonce se lit d'une traite.
const LONG: usize = 600;
const LINES: usize = 5;
const WIDTH: usize = 220;
const MARKS: &[&str] = &[
    "date limite",
    "deadline",
    "avant le",
    "cloture",
    "eligib",
    "conditions",
    "candidat",
    "requis",
    "exige",
    "montant",
    "bourse",
    "salaire",
    "fcfa",
    "xaf",
    "eur",
    "usd",
    "dossier",
    "pieces",
    "postuler",
    "apply",
    "required",
    "must",
];

fn sentences(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let end = c == '\n'
            || (matches!(c, '.' | '!' | '?') && chars.peek().is_none_or(|n| n.is_whitespace()));
        if c != '\n' {
            current.push(c);
        }
        if end {
            out.push(std::mem::take(&mut current));
        }
    }
    out.push(current);
    out.iter()
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| s.chars().count() >= 25)
        .collect()
}

pub fn summarize(body: &str) -> Vec<String> {
    if body.chars().count() <= LONG {
        return vec![];
    }
    let all = sentences(body);
    let mut ranked: Vec<(usize, usize)> = all
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let folded = fold(s);
            let hits = MARKS.iter().filter(|m| folded.contains(*m)).count();
            // La première phrase dit de quoi il s'agit.
            (if i == 0 { usize::MAX } else { hits }, i)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut kept: Vec<usize> = ranked.into_iter().take(LINES).map(|(_, i)| i).collect();
    kept.sort_unstable();
    kept.into_iter()
        .map(|i| {
            let s = &all[i];
            if s.chars().count() > WIDTH {
                format!("{}…", s.chars().take(WIDTH).collect::<String>())
            } else {
                s.clone()
            }
        })
        .collect()
}
