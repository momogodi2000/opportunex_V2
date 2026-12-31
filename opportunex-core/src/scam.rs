use crate::text::fold;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Level {
    AucunSignal,
    Prudence,
    RisqueEleve,
}
#[derive(Debug, Clone, Serialize)]
pub struct Signal {
    pub code: &'static str,
    pub points: u32,
    pub why: &'static str,
}
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub score: u32,
    pub level: Level,
    pub signals: Vec<Signal>,
}

pub struct Context<'a> {
    pub text: &'a str,
    pub url: Option<&'a str>,
    pub official_domains: &'a [&'a str],
}

/// Bouclier anti-arnaque : chaque point est expliqué, aucun verdict n'est caché.
pub fn analyse(c: &Context) -> Report {
    let t = fold(c.text);
    let any = |w: &[&str]| w.iter().any(|x| t.contains(x));
    let mut s = vec![];
    let mut add = |on: bool, code, points, why| {
        if on {
            s.push(Signal { code, points, why })
        }
    };
    let negated = any(&[
        "aucun frais",
        "sans frais",
        "gratuit",
        "ne demande jamais",
        "ne demandons jamais",
        "no fee",
        "free of charge",
        "never ask",
    ]);
    let fee = any(&[
        "frais de dossier",
        "frais de traitement",
        "frais de visa",
        "frais d'inscription",
        "frais de formation",
        "caution",
        "processing fee",
        "application fee",
        "registration fee",
    ]);
    let money = any(&[
        "orange money",
        "mobile money",
        "mtn momo",
        "western union",
        "moneygram",
        "envoyez",
        "versez",
        "send money",
        "depot sur le",
    ]);
    add(
        fee && !negated,
        "A1",
        45,
        "On vous demande de payer pour postuler.",
    );
    add(
        money && fee && !negated,
        "A2",
        25,
        "Le paiement va vers un compte mobile ou un transfert personnel.",
    );
    add(
        any(&[
            "code pin",
            "code secret",
            "mot de passe",
            "your password",
            "pin code",
            "code recu par sms",
            "otp",
        ]) && !any(&["ne communiquez", "ne donnez jamais", "never share"]),
        "A3",
        60,
        "On vous demande un code ou un mot de passe.",
    );
    add(
        any(&["@gmail.", "@yahoo.", "@hotmail.", "@outlook."]),
        "A4",
        15,
        "Le contact utilise une adresse gratuite, pas celle de l'organisme.",
    );
    add(
        any(&[
            "dans les 24",
            "urgent",
            "places limitees",
            "derniere chance",
            "act now",
            "within 24 hours",
        ]),
        "A5",
        10,
        "Le message vous presse.",
    );
    add(
        any(&[
            "vous avez ete retenu",
            "vous etes selectionne",
            "sans entretien",
            "embauche immediate",
            "you have been selected",
            "no interview",
        ]),
        "A6",
        20,
        "La sélection est annoncée sans vraie procédure.",
    );
    add(
        any(&[
            "uniquement par whatsapp",
            "whatsapp only",
            "contactez-nous sur whatsapp",
            "telegram",
        ]),
        "A7",
        15,
        "Tout passe par une messagerie privée.",
    );
    if let Some(host) = c
        .url
        .and_then(|u| url::Url::parse(u).ok())
        .and_then(|u| u.host_str().map(str::to_string))
    {
        let host = host.trim_start_matches("www.").to_string();
        let official = c
            .official_domains
            .iter()
            .any(|d| host == *d || host.ends_with(&format!(".{d}")));
        let copy = !official && c.official_domains.iter().any(|d| lookalike(&host, d));
        add(
            copy,
            "A8",
            50,
            "L'adresse du site imite celle d'un organisme connu.",
        );
        add(
            host.contains("xn--"),
            "A9",
            25,
            "L'adresse contient des caractères trompeurs.",
        );
    }
    let score = s.iter().map(|x| x.points).sum::<u32>().min(100);
    let level = match score {
        0..=14 => Level::AucunSignal,
        15..=44 => Level::Prudence,
        _ => Level::RisqueEleve,
    };
    Report {
        score,
        level,
        signals: s,
    }
}
fn lookalike(host: &str, official: &str) -> bool {
    let brand = official.split('.').next().unwrap_or("");
    let norm = |s: &str| {
        s.replace('0', "o")
            .replace('1', "l")
            .replace("rn", "m")
            .replace('-', "")
    };
    let label = norm(host.split('.').next().unwrap_or(""));
    let b = norm(brand);
    brand.len() >= 5 && (host.split('.').any(|p| norm(p).contains(&b)) || distance(&label, &b) == 1)
}
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let cost = prev + (ca != b[j]) as usize;
            prev = row[j + 1];
            row[j + 1] = cost.min(prev + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}
