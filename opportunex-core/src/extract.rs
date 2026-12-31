use crate::text::fold;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    Explicite,
    Deduit,
    Genere,
    NonPrecise,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub value: Option<String>,
    pub provenance: Provenance,
    pub evidence: Option<String>,
}
impl Field {
    pub fn missing() -> Self {
        Field {
            value: None,
            provenance: Provenance::NonPrecise,
            evidence: None,
        }
    }
    pub fn display(&self) -> &str {
        self.value.as_deref().unwrap_or("Non précisé")
    }
}
const MONTHS: [(&str, &str); 12] = [
    ("janvier", "january"),
    ("fevrier", "february"),
    ("mars", "march"),
    ("avril", "april"),
    ("mai", "may"),
    ("juin", "june"),
    ("juillet", "july"),
    ("aout", "august"),
    ("septembre", "september"),
    ("octobre", "october"),
    ("novembre", "november"),
    ("decembre", "december"),
];
const MARKERS: &[&str] = &[
    "date limite",
    "cloture",
    "au plus tard",
    "avant le",
    "deadline",
    "closing date",
    "no later than",
];

fn valid(y: u32, m: u32, d: u32) -> bool {
    let leap = (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400);
    let max = match m {
        4 | 6 | 9 | 11 => 30,
        2 => 28 + leap as u32,
        1..=12 => 31,
        _ => 0,
    };
    (2000..2100).contains(&y) && d >= 1 && d <= max
}
fn date_in(s: &str) -> Option<String> {
    let w: Vec<&str> = s
        .split(|c: char| c.is_whitespace() || ",;:()".contains(c))
        .map(|x| x.trim_matches('.'))
        .filter(|x| !x.is_empty())
        .collect();
    let day = |x: &str| {
        x.trim_end_matches(|c: char| c.is_alphabetic())
            .parse::<u32>()
            .ok()
    };
    for i in 0..w.len() {
        let p: Vec<u32> = w[i]
            .split(['/', '-', '.'])
            .filter_map(|x| x.parse().ok())
            .collect();
        if p.len() == 3 {
            let (y, m, d) = if p[0] > 31 {
                (p[0], p[1], p[2])
            } else {
                (p[2], p[1], p[0])
            };
            if valid(y, m, d) {
                return Some(format!("{y:04}-{m:02}-{d:02}"));
            }
        }
        if let Some(m) = MONTHS.iter().position(|(f, e)| w[i] == *f || w[i] == *e) {
            let m = m as u32 + 1;
            let before = i.checked_sub(1).and_then(|k| day(w[k]));
            let (d, y) = match before {
                Some(d) => (Some(d), w.get(i + 1).and_then(|x| x.parse().ok())),
                None => (
                    w.get(i + 1).and_then(|x| day(x)),
                    w.get(i + 2).and_then(|x| x.parse().ok()),
                ),
            };
            if let (Some(d), Some(y)) = (d, y) {
                if valid(y, m, d) {
                    return Some(format!("{y:04}-{m:02}-{d:02}"));
                }
            }
        }
    }
    None
}
/// Une date n'est acceptée que dans une phrase qui parle de clôture.
pub fn deadline(text: &str) -> Field {
    for s in text.split(['\n', '!', '?']).flat_map(|l| l.split(". ")) {
        let f = fold(s);
        if let Some(k) = MARKERS.iter().filter_map(|m| f.find(m)).min() {
            if let Some(d) = date_in(&f[k..]) {
                return Field {
                    value: Some(d),
                    provenance: Provenance::Explicite,
                    evidence: Some(s.trim().into()),
                };
            }
        }
    }
    Field::missing()
}
/// Une réponse d'IA n'est gardée que si sa preuve existe mot pour mot dans l'annonce.
pub fn verify_ai(field: Field, source: &str) -> Field {
    match (&field.value, &field.evidence, field.provenance) {
        (Some(_), Some(e), Provenance::Explicite)
            if e.trim().len() >= 6 && source.contains(e.trim()) =>
        {
            field
        }
        _ => Field::missing(),
    }
}
#[derive(Debug, PartialEq, Clone)]
pub struct FeedItem {
    pub title: String,
    pub link: String,
    pub description: String,
}
pub fn rss(xml: &str) -> Result<Vec<FeedItem>, String> {
    use quick_xml::{events::Event, Reader};
    if xml.len() > 10 * 1024 * 1024 {
        return Err("flux trop volumineux".into());
    }
    let mut r = Reader::from_str(xml);
    let (mut out, mut cur, mut tag) = (vec![], None::<FeedItem>, String::new());
    loop {
        match r.read_event().map_err(|e| e.to_string())? {
            Event::DocType(_) => return Err("DOCTYPE refusé".into()),
            Event::Start(e) => {
                tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if tag == "item" || tag == "entry" {
                    cur = Some(FeedItem {
                        title: String::new(),
                        link: String::new(),
                        description: String::new(),
                    })
                }
                atom_link(&mut cur, &e);
            }
            // Atom place l'adresse dans un attribut d'une balise vide.
            Event::Empty(e) => atom_link(&mut cur, &e),
            Event::Text(t) => push(&mut cur, &tag, &t.decode().map_err(|e| e.to_string())?),
            // Seules les entités standard sont acceptées ; toute autre arrête la lecture.
            Event::GeneralRef(r) => {
                let name = r.decode().map_err(|e| e.to_string())?;
                let c = match name.as_ref() {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    _ => r
                        .resolve_char_ref()
                        .map_err(|e| e.to_string())?
                        .ok_or("entité refusée")?,
                };
                push(&mut cur, &tag, &c.to_string());
            }
            Event::CData(t) => push(&mut cur, &tag, &String::from_utf8_lossy(&t)),
            Event::End(e) => {
                if matches!(e.local_name().as_ref(), b"item" | b"entry") {
                    if let Some(mut i) = cur.take() {
                        i.title = i.title.trim().into();
                        i.link = i.link.trim().into();
                        i.description = i.description.trim().into();
                        if !i.title.is_empty() && !i.link.is_empty() {
                            out.push(i)
                        }
                    }
                }
                tag.clear();
            }
            Event::Eof => return Ok(out),
            _ => {}
        }
    }
}
fn atom_link(cur: &mut Option<FeedItem>, e: &quick_xml::events::BytesStart) {
    let Some(item) = cur else { return };
    if e.local_name().as_ref() != b"link" {
        return;
    }
    let attr = |name: &str| {
        e.try_get_attribute(name)
            .ok()
            .flatten()
            .map(|a| String::from_utf8_lossy(&a.value).replace("&amp;", "&"))
    };
    if attr("rel").is_none_or(|r| r == "alternate") {
        if let Some(href) = attr("href") {
            item.link = href;
        }
    }
}
fn push(cur: &mut Option<FeedItem>, tag: &str, t: &str) {
    if let Some(i) = cur {
        match tag {
            "title" => i.title.push_str(t),
            "link" => i.link.push_str(t),
            "description" | "summary" | "content" => i.description.push_str(t),
            _ => {}
        }
    }
}

/// Données structurées schema.org d'une page (JSON-LD) : offres d'emploi, subventions et
/// événements. Rien n'est complété : une annonce sans intitulé ou sans adresse est écartée.
pub fn json_ld(html: &str, base: &url::Url) -> Vec<FeedItem> {
    let lower = html.to_ascii_lowercase();
    let mut found = vec![];
    let mut at = 0;
    while let Some(open) = lower[at..].find("<script") {
        let tag = at + open;
        let Some(close) = lower[tag..].find('>') else {
            break;
        };
        let start = tag + close + 1;
        let Some(end) = lower[start..].find("</script") else {
            break;
        };
        if lower[tag..start].contains("application/ld+json") {
            if let Ok(value) = serde_json::from_str(html[start..start + end].trim()) {
                walk(&value, 0, &mut found);
            }
        }
        at = start + end;
    }
    // Sans adresse propre, seule une annonce unique peut prendre celle de la page.
    let alone = found.len() == 1;
    found
        .into_iter()
        .filter_map(|(mut item, url)| {
            item.link = match url {
                Some(u) => base.join(&u).ok()?.to_string(),
                None if alone => base.to_string(),
                None => return None,
            };
            Some(item)
        })
        .take(200)
        .collect()
}

fn text_of<'a>(v: &'a serde_json::Value, path: &[&str]) -> Option<&'a str> {
    let mut v = v;
    for key in path {
        v = v.get(key)?;
        if let Some(first) = v.as_array().and_then(|a| a.first()) {
            v = first;
        }
    }
    v.as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn walk(v: &serde_json::Value, depth: u8, out: &mut Vec<(FeedItem, Option<String>)>) {
    if depth > 6 || out.len() >= 200 {
        return;
    }
    if let Some(list) = v.as_array() {
        list.iter().for_each(|x| walk(x, depth + 1, out));
        return;
    }
    let kinds: Vec<&str> = match v.get("@type") {
        Some(serde_json::Value::String(s)) => vec![s],
        Some(serde_json::Value::Array(a)) => a.iter().filter_map(|x| x.as_str()).collect(),
        _ => vec![],
    };
    let wanted = kinds
        .iter()
        .any(|k| matches!(*k, "JobPosting" | "Grant" | "MonetaryGrant") || k.ends_with("Event"));
    if !wanted {
        for key in ["@graph", "itemListElement", "item", "mainEntity"] {
            if let Some(x) = v.get(key) {
                walk(x, depth + 1, out);
            }
        }
        return;
    }
    let Some(title) = text_of(v, &["title"]).or_else(|| text_of(v, &["name"])) else {
        return;
    };
    let mut body = vec![];
    // La clôture publiée passe en tête : c'est elle qui fait foi.
    if let Some(date) = text_of(v, &["validThrough"]).and_then(|d| d.get(..10)) {
        body.push(format!("Date limite : {date}"));
    }
    if let Some(date) = text_of(v, &["startDate"]).and_then(|d| d.get(..10)) {
        body.push(format!("Début : {date}"));
    }
    for path in [
        &["hiringOrganization", "name"][..],
        &["organizer", "name"],
        &["funder", "name"],
        &["jobLocation", "address", "addressLocality"],
        &["jobLocation", "address", "addressCountry"],
        &["location", "name"],
        &["description"],
    ] {
        if let Some(t) = text_of(v, path) {
            body.push(t.to_string());
        }
    }
    let item = FeedItem {
        title: title.into(),
        link: String::new(),
        description: body.join(". "),
    };
    out.push((item, text_of(v, &["url"]).map(String::from)));
}
