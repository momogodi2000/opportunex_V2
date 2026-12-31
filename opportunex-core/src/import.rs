//! Import d'un CV (EF-03) : lecture locale du texte, puis propositions.
//! Rien n'entre dans le profil sans que la personne l'ait coché, et rien n'est déduit :
//! une date sans mois ou un niveau de langue non écrit restent vides.
use crate::{
    data::Data,
    profile::{self, Education, Experience, Language, ProfileError, Skill, UserProfile},
    store::Store,
    text::fold,
};
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read};

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
const MAX_XML: u64 = 20 * 1024 * 1024;
const MAX_ITEMS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ImportError {
    #[error("fichier trop gros")]
    Size,
    #[error("format non reconnu")]
    Format,
    #[error("aucun texte lisible")]
    Empty,
}
impl ImportError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Size => "cvsize",
            Self::Format => "cvformat",
            Self::Empty => "cvempty",
        }
    }
}

/// Texte d'un PDF, DOCX ou TXT. Le format est reconnu au contenu, pas au nom.
/// Aucune macro, aucun lien et aucun contenu actif n'est exécuté ni suivi.
pub fn text(bytes: &[u8]) -> Result<String, ImportError> {
    if bytes.len() > MAX_BYTES {
        return Err(ImportError::Size);
    }
    let out = if bytes.starts_with(b"%PDF") {
        pdf_extract::extract_text_from_mem(bytes).map_err(|_| ImportError::Format)?
    } else if bytes.starts_with(b"PK") {
        docx(bytes)?
    } else if bytes.contains(&0) {
        return Err(ImportError::Format);
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
            // Anciens fichiers texte en Latin-1.
            Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
        }
    };
    if out.chars().filter(|c| c.is_alphabetic()).count() < 20 {
        return Err(ImportError::Empty);
    }
    Ok(out)
}

fn docx(bytes: &[u8]) -> Result<String, ImportError> {
    let bad = |_| ImportError::Format;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(bad)?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .map_err(bad)?
        .take(MAX_XML)
        .read_to_string(&mut xml)
        .map_err(|_| ImportError::Format)?;
    let mut reader = quick_xml::Reader::from_str(&xml);
    let (mut out, mut inside) = (String::new(), false);
    loop {
        match reader.read_event().map_err(|_| ImportError::Format)? {
            Event::Start(e) if e.local_name().as_ref() == b"t" => inside = true,
            Event::End(e) => match e.local_name().as_ref() {
                b"t" => inside = false,
                b"p" => out.push('\n'),
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                b"tab" => out.push(' '),
                b"br" => out.push('\n'),
                _ => {}
            },
            Event::Text(t) if inside => out.push_str(&t.decode().map_err(|_| ImportError::Format)?),
            Event::GeneralRef(r) if inside => {
                let name = r.decode().map_err(|_| ImportError::Format)?;
                let c = match r.resolve_char_ref() {
                    Ok(Some(c)) => Some(c),
                    _ => match name.as_ref() {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        _ => None,
                    },
                };
                out.extend(c);
            }
            Event::Eof => return Ok(out),
            _ => {}
        }
    }
}

/// Élément proposé, avec la ligne du CV dont il vient.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Found<T> {
    pub value: T,
    pub source: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Proposal {
    pub name: Option<Found<String>>,
    pub links: Vec<Found<String>>,
    pub education: Vec<Found<Education>>,
    pub experience: Vec<Found<Experience>>,
    pub skills: Vec<Found<Skill>>,
    pub languages: Vec<Found<Language>>,
    pub certifications: Vec<Found<String>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Head,
    Education,
    Experience,
    Skills,
    Languages,
    Certifications,
    Other,
}

/// Un titre de rubrique est court et fait seulement de mots de titre : « Certificat
/// Excel avancé » est une ligne de contenu, pas un titre.
fn heading(line: &str) -> Option<Section> {
    const TITLES: [(Section, &str); 6] = [
        (Section::Education, "formation education etudes etude diplome diplomes cursus academic"),
        (Section::Experience, "experience experiences stages employment"),
        (Section::Skills, "competence competences skills aptitudes outils savoir savoirs"),
        (Section::Languages, "langue langues languages"),
        (Section::Certifications, "certification certifications certificats certificates"),
        (Section::Other, "profil profile projet projets project projects loisirs interets interests hobbies reference references objectif summary about benevolat divers contact"),
    ];
    const EXTRA: &str = "professionnel professionnelle professionnelles professionnels professional work academique academiques technique techniques technical personnel personnels personnelle personal linguistiques parcours et and de des mes my faire etre a propos centres d";
    let f = fold(line);
    let words: Vec<&str> = f
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() || words.len() > 4 {
        return None;
    }
    let title_of = |w: &str| {
        TITLES
            .iter()
            .find(|(_, list)| list.split(' ').any(|t| t == w))
            .map(|&(section, _)| section)
    };
    if words
        .iter()
        .any(|w| title_of(w).is_none() && !EXTRA.split(' ').any(|e| e == *w))
    {
        return None;
    }
    // « Parcours professionnel » et « À propos » n'ont pas de mot principal.
    match words.iter().find_map(|w| title_of(w)) {
        Some(section) => Some(section),
        None if words.contains(&"parcours") => Some(Section::Experience),
        None if words.contains(&"propos") => Some(Section::Other),
        None => None,
    }
}

fn bulleted(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(['•', '●', '▪', '◦', '-', '*', '–', '·', '➢', '✔'])?;
    Some(rest.trim())
}

/// Mois écrit en chiffres ou en lettres ; une année seule ne donne pas de mois.
fn month_number(word: &str) -> Option<u32> {
    const NAMES: [(&str, u32); 17] = [
        ("janv", 1),
        ("jan", 1),
        ("fev", 2),
        ("feb", 2),
        ("mar", 3),
        ("avr", 4),
        ("apr", 4),
        ("mai", 5),
        ("may", 5),
        ("juin", 6),
        ("jun", 6),
        ("juil", 7),
        ("jul", 7),
        ("aou", 8),
        ("aug", 8),
        ("sep", 9),
        ("oct", 10),
    ];
    let w = fold(word);
    let w = w.trim_end_matches('.');
    if w.starts_with("nov") {
        return Some(11);
    }
    if w.starts_with("dec") {
        return Some(12);
    }
    if !w.chars().all(char::is_alphabetic) {
        return None;
    }
    NAMES
        .iter()
        .find(|(n, _)| w.starts_with(n))
        .map(|&(_, m)| m)
}

struct Date {
    /// `AAAA-MM`, ou vide si le mois n'est pas écrit.
    value: String,
    year: u16,
    from: usize,
    to: usize,
}

fn words(line: &str) -> Vec<(usize, &str)> {
    line.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '–' | '—' | '|' | ','))
        .filter(|w| !w.is_empty())
        .map(|w| (w.as_ptr() as usize - line.as_ptr() as usize, w))
        .collect()
}

fn year(word: &str) -> Option<u16> {
    let y: u16 = word.parse().ok()?;
    (word.len() == 4 && (1950..=2100).contains(&y)).then_some(y)
}

fn dates(line: &str) -> Vec<Date> {
    let words = words(line);
    let mut out: Vec<Date> = vec![];
    for (i, &(at, raw)) in words.iter().enumerate() {
        let end = at + raw.len();
        let word = raw.trim_matches(|c: char| matches!(c, '.' | ':' | ';'));
        let mut push = |y: u16, m: Option<u32>, from: usize| {
            out.push(Date {
                value: m.map(|m| format!("{y}-{m:02}")).unwrap_or_default(),
                year: y,
                from,
                to: end,
            })
        };
        // 03/2022, 2022-03, 2019-2021
        if let Some((a, b)) = word.split_once(['/', '-']) {
            match (year(a), year(b), a.parse::<u32>(), b.parse::<u32>()) {
                (Some(x), Some(y), ..) => {
                    push(x, None, at);
                    push(y, None, at);
                }
                (None, Some(y), Ok(m @ 1..=12), _) => push(y, Some(m), at),
                (Some(y), None, _, Ok(m @ 1..=12)) => push(y, Some(m), at),
                _ => {}
            }
        } else if let Some(y) = year(word) {
            let before = i.checked_sub(1).map(|j| words[j]);
            match before.and_then(|(p, w)| Some((p, month_number(w)?))) {
                Some((p, m)) => push(y, Some(m), p),
                None => push(y, None, at),
            }
        }
    }
    out
}

fn ongoing(line: &str) -> Option<usize> {
    let f = line.to_lowercase();
    [
        "aujourd'hui",
        "aujourd’hui",
        "en cours",
        "à ce jour",
        "present",
        "présent",
        "actuel",
        "current",
        "now",
    ]
    .iter()
    .filter_map(|w| f.find(w))
    .min()
}

/// La ligne sans ses dates, découpée en morceaux (poste, organisme…).
fn parts(line: &str) -> Vec<String> {
    let mut kept = line.to_string();
    let mut spans: Vec<(usize, usize)> = dates(line).iter().map(|d| (d.from, d.to)).collect();
    spans.sort_unstable();
    spans.dedup();
    for (from, to) in spans.into_iter().rev() {
        kept.replace_range(from..to, " | ");
    }
    let mut kept = kept.replace(" chez ", " | ").replace(" at ", " | ");
    for mark in [" - ", " – ", " — ", ", ", "(", ")", " : ", "\t"] {
        kept = kept.replace(mark, "|");
    }
    kept.split('|')
        .map(|p| {
            p.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '+' | '#' | '.'))
                .trim()
        })
        .filter(|p| {
            !p.is_empty()
                && ![
                    "depuis",
                    "de",
                    "a",
                    "au",
                    "from",
                    "to",
                    "since",
                    "en cours",
                    "present",
                    "aujourd'hui",
                    "aujourd’hui",
                    "current",
                    "now",
                ]
                .contains(&fold(p).as_str())
        })
        .map(str::to_string)
        .collect()
}

const DEGREES: [&str; 14] = [
    "licence",
    "master",
    "bts",
    "dut",
    "doctorat",
    "phd",
    "bachelor",
    "baccalaureat",
    "bac ",
    "probatoire",
    "bepc",
    "ingenieur",
    "hnd",
    "gce",
];
const SCHOOLS: [&str; 8] = [
    "universite",
    "university",
    "ecole",
    "institut",
    "lycee",
    "college",
    "school",
    "faculte",
];

fn education(line: &str) -> Education {
    let mut e = Education {
        year: dates(line).iter().map(|d| d.year).max(),
        ..Education::default()
    };
    for part in parts(line) {
        let f = format!("{} ", fold(&part));
        if e.school.is_empty() && SCHOOLS.iter().any(|s| f.contains(s)) {
            e.school = part;
        } else if e.level.is_empty() && DEGREES.iter().any(|d| f.starts_with(d)) {
            e.level = part;
        } else if e.field.is_empty() {
            e.field = part;
        }
    }
    e
}

fn experience(line: &str) -> Experience {
    let found = dates(line);
    let mut e = Experience::default();
    if let Some(first) = found.first() {
        e.start = first.value.clone();
    }
    // Sans fin écrite et sans « en cours », on ne prétend pas que le poste continue.
    if let Some(last) = found.get(1) {
        e.end = last.value.clone();
    }
    let mut parts = parts(line).into_iter();
    e.role = parts.next().unwrap_or_default();
    e.employer = parts.next().unwrap_or_default();
    e
}

fn link(word: &str) -> Option<String> {
    let w = word.trim_matches(|c: char| matches!(c, ',' | ';' | '.' | '(' | ')' | '<' | '>'));
    if w.contains('@') {
        return None;
    }
    let known = ["linkedin.com/", "github.com/", "www."]
        .iter()
        .any(|k| w.to_lowercase().contains(k));
    if w.starts_with("https://") || w.starts_with("http://") {
        Some(w.to_string())
    } else if known {
        Some(format!("https://{w}"))
    } else {
        None
    }
}

fn push<T: PartialEq>(list: &mut Vec<Found<T>>, value: T, source: &str) {
    if list.len() < MAX_ITEMS && !list.iter().any(|f| f.value == value) {
        list.push(Found {
            value,
            source: source.chars().take(200).collect(),
        });
    }
}

fn short(s: &str) -> String {
    s.chars().take(200).collect()
}

pub fn propose(data: &Data, text: &str) -> Proposal {
    let mut p = Proposal::default();
    let mut section = Section::Head;
    let mut after_bullet = false;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        for word in line.split_whitespace() {
            if let Some(url) = link(word) {
                push(&mut p.links, url, line);
            }
        }
        if let Some(next) = heading(line) {
            section = next;
            after_bullet = false;
            continue;
        }
        let bullet = bulleted(line);
        let body = bullet.unwrap_or(line);
        match section {
            Section::Head => {
                let words = body.split_whitespace().count();
                let plain = body
                    .chars()
                    .all(|c| c.is_alphabetic() || " -'’.".contains(c));
                let title = ["curriculum vitae", "resume", "cv"].contains(&fold(body).as_str());
                if p.name.is_none() && plain && !title && (2..=5).contains(&words) {
                    p.name = Some(Found {
                        value: short(body),
                        source: short(line),
                    });
                }
            }
            Section::Experience => {
                let dated = !dates(body).is_empty() || ongoing(body).is_some();
                let current = p.experience.last_mut();
                match current {
                    // Une ligne de dates seule complète le poste qui la précède.
                    Some(e)
                        if bullet.is_none()
                            && dated
                            && parts(body).is_empty()
                            && e.value.start.is_empty() =>
                    {
                        let found = experience(body);
                        (e.value.start, e.value.end) = (found.start, found.end);
                    }
                    Some(e) if bullet.is_some() || (!dated && !after_bullet && body.len() > 60) => {
                        if !e.value.missions.is_empty() {
                            e.value.missions.push('\n');
                        }
                        e.value.missions.push_str(body);
                    }
                    _ => push(&mut p.experience, experience(body), line),
                }
                after_bullet = bullet.is_some();
            }
            Section::Education => {
                let entry = education(body);
                match p.education.last_mut() {
                    // Établissement ou année sur la ligne suivante : même diplôme.
                    Some(last)
                        if entry.level.is_empty()
                            && (last.value.school.is_empty() || last.value.year.is_none())
                            && (!entry.school.is_empty() || entry.field.is_empty()) =>
                    {
                        if last.value.school.is_empty() {
                            last.value.school = entry.school;
                        }
                        last.value.year = last.value.year.or(entry.year);
                    }
                    _ => push(&mut p.education, entry, line),
                }
            }
            Section::Skills => {
                let list = body.split_once(':').map_or(body, |(_, rest)| rest);
                for name in list.split([',', ';', '|', '•', '·', '/']) {
                    let name = name.trim().trim_end_matches('.');
                    if (1..=6).contains(&name.split_whitespace().count())
                        && name.chars().count() <= 60
                    {
                        let skill = Skill {
                            name: name.into(),
                            ..Skill::default()
                        };
                        push(&mut p.skills, skill, line);
                    }
                }
            }
            Section::Languages => {
                for one in body.split([',', ';', '|', '•', '·']) {
                    let cefr = one
                        .split(|c: char| !c.is_alphanumeric())
                        .map(str::to_uppercase)
                        .find(|w| ["A1", "A2", "B1", "B2", "C1", "C2"].contains(&w.as_str()));
                    let name = one
                        .split(|c: char| !c.is_alphabetic())
                        .find(|w| !w.is_empty())
                        .unwrap_or_default();
                    if name.chars().count() > 2 {
                        let language = Language {
                            name: name.into(),
                            cefr: cefr.unwrap_or_default(),
                        };
                        push(&mut p.languages, language, one.trim());
                    }
                }
            }
            Section::Certifications => push(&mut p.certifications, short(body), line),
            Section::Other => {}
        }
    }
    // Compétences connues citées ailleurs dans le CV, avec leur mention.
    for name in data.skills_in(text) {
        if !p.skills.iter().any(|s| fold(&s.value.name) == fold(&name)) {
            let folded = fold(&name);
            let source = text
                .lines()
                .find(|l| fold(l).contains(&folded))
                .unwrap_or_default();
            let skill = Skill {
                name,
                ..Skill::default()
            };
            push(&mut p.skills, skill, source.trim());
        }
    }
    p
}

/// Ce que la personne a coché et éventuellement corrigé.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    pub name: String,
    pub links: Vec<String>,
    pub education: Vec<Education>,
    pub experience: Vec<Experience>,
    pub skills: Vec<Skill>,
    pub languages: Vec<Language>,
    pub certifications: Vec<String>,
}

/// Ajoute au profil sans rien retirer ; un doublon exact n'est pas ajouté deux fois.
pub fn apply(store: &Store, chosen: Chosen) -> Result<UserProfile, ProfileError> {
    let mut p = profile::load(store)?;
    if !chosen.name.trim().is_empty() {
        p.name = chosen.name;
    }
    for url in chosen.links {
        let slot = if url.contains("linkedin.com") {
            &mut p.links.linkedin
        } else if url.contains("github.com") {
            &mut p.links.github
        } else if p.links.website.is_empty() || p.links.website == url {
            &mut p.links.website
        } else {
            &mut p.links.portfolio
        };
        *slot = url;
    }
    for e in chosen.education {
        if !p.education.contains(&e) {
            p.education.push(e);
        }
    }
    for e in chosen.experience {
        if !p.experience.contains(&e) {
            p.experience.push(e);
        }
    }
    for s in chosen.skills {
        if !p.skills.iter().any(|x| fold(&x.name) == fold(&s.name)) {
            p.skills.push(s);
        }
    }
    for l in chosen.languages {
        if !p.languages.iter().any(|x| fold(&x.name) == fold(&l.name)) {
            p.languages.push(l);
        }
    }
    p.certifications.extend(chosen.certifications);
    profile::save(store, p)
}

#[derive(Debug, Clone, Serialize)]
pub struct StoredFile {
    pub id: i64,
    pub name: String,
    pub added_at: i64,
    pub size: i64,
}

/// Copie facultative du CV d'origine, dans la base chiffrée (EF-03.05).
pub fn keep(store: &Store, name: &str, bytes: &[u8], now: u64) -> rusqlite::Result<()> {
    // Le même fichier n'est pas gardé deux fois.
    store.c.execute(
        "INSERT INTO cv_file(name,added_at,content) SELECT ?1,?2,?3
         WHERE NOT EXISTS (SELECT 1 FROM cv_file WHERE content=?3)",
        rusqlite::params![name, now as i64, bytes],
    )?;
    Ok(())
}

pub fn files(store: &Store) -> rusqlite::Result<Vec<StoredFile>> {
    let mut q = store
        .c
        .prepare("SELECT id,name,added_at,length(content) FROM cv_file ORDER BY id DESC")?;
    let rows = q.query_map([], |r| {
        Ok(StoredFile {
            id: r.get(0)?,
            name: r.get(1)?,
            added_at: r.get(2)?,
            size: r.get(3)?,
        })
    })?;
    rows.collect()
}

pub fn remove_file(store: &Store, id: i64) -> rusqlite::Result<()> {
    // La page effacée est réécrite : le contenu ne reste pas dans la base.
    store.c.execute_batch("PRAGMA secure_delete=ON")?;
    store.c.execute("DELETE FROM cv_file WHERE id=?", [id])?;
    Ok(())
}
