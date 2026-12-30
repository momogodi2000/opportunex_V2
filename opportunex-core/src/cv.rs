//! CV lisible par les logiciels de tri : une colonne, titres courants, aucun tableau.
use crate::{data::Data, text::fold};
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Write};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Entry {
    pub title: String,
    pub place: String,
    pub from: String,
    pub to: String,
    pub facts: Vec<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Cv {
    pub name: String,
    pub target: String,
    pub email: String,
    pub phone: String,
    pub city: String,
    pub links: Vec<String>,
    pub summary: String,
    pub skills: Vec<String>,
    pub projects: Vec<Entry>,
    pub experience: Vec<Entry>,
    pub education: Vec<Entry>,
    pub languages: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Name,
    Contact,
    Heading,
    Item,
    Bullet,
    Text,
}

impl Cv {
    /// Un débutant montre ses projets avant l'expérience ; les rubriques vides disparaissent.
    pub fn lines(&self) -> Vec<(Kind, String)> {
        let mut o = vec![(Kind::Name, self.name.clone())];
        if !self.target.is_empty() {
            o.push((Kind::Text, self.target.clone()))
        }
        let mut c = vec![self.city.clone(), self.phone.clone(), self.email.clone()];
        c.extend(self.links.clone());
        o.push((
            Kind::Contact,
            c.into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(" | "),
        ));
        if !self.summary.is_empty() {
            o.push((Kind::Heading, "Profil".into()));
            o.push((Kind::Text, self.summary.clone()))
        }
        if !self.skills.is_empty() {
            o.push((Kind::Heading, "Compétences".into()));
            o.push((Kind::Text, self.skills.join(", ")))
        }
        let blocks = if self.experience.is_empty() {
            [
                ("Projets", &self.projects),
                ("Formation", &self.education),
                ("Expérience professionnelle", &self.experience),
            ]
        } else {
            [
                ("Expérience professionnelle", &self.experience),
                ("Projets", &self.projects),
                ("Formation", &self.education),
            ]
        };
        for (h, list) in blocks {
            if list.is_empty() {
                continue;
            }
            o.push((Kind::Heading, h.into()));
            for e in list {
                let dates = [e.from.as_str(), e.to.as_str()]
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join(" - ");
                o.push((
                    Kind::Item,
                    [e.title.clone(), e.place.clone(), dates]
                        .into_iter()
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join(", "),
                ));
                o.extend(e.facts.iter().map(|f| (Kind::Bullet, f.clone())));
            }
        }
        if !self.languages.is_empty() {
            o.push((Kind::Heading, "Langues".into()));
            o.push((Kind::Text, self.languages.join(", ")))
        }
        o
    }
    pub fn text(&self) -> String {
        self.lines()
            .into_iter()
            .map(|(k, t)| {
                if k == Kind::Bullet {
                    format!("- {t}\n")
                } else {
                    format!("{t}\n")
                }
            })
            .collect()
    }
    /// Compare le CV à une annonce. Un mot absent du profil est conseillé, jamais ajouté.
    pub fn coverage(&self, d: &Data, notice: &str) -> Coverage {
        let need = d.skills_in(notice);
        let mine = d.skills_in(&self.text());
        let (found, missing): (Vec<_>, Vec<_>) = need.into_iter().partition(|s| mine.contains(s));
        let total = found.len() + missing.len();
        Coverage {
            percent: (total > 0).then(|| (found.len() * 100 / total) as u32),
            found,
            missing,
        }
    }
    /// Contrôle avant export : chaque remarque propose une action.
    pub fn check(&self) -> Vec<&'static str> {
        let mut r = vec![];
        let all: Vec<&Entry> = self
            .experience
            .iter()
            .chain(&self.projects)
            .chain(&self.education)
            .collect();
        let mut add = |bad: bool, m| {
            if bad {
                r.push(m)
            }
        };
        add(
            self.name.trim().split(' ').count() < 2,
            "Écrire le nom et le prénom.",
        );
        let mail = self
            .email
            .split_once('@')
            .is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !self.email.contains(' '));
        add(!mail, "Corriger l'adresse électronique.");
        add(
            self.phone.chars().filter(char::is_ascii_digit).count() < 8,
            "Ajouter un numéro de téléphone complet.",
        );
        add(
            self.target.is_empty(),
            "Indiquer le poste ou le stage visé.",
        );
        add(
            self.skills.len() < 4,
            "Citer au moins quatre compétences réelles.",
        );
        add(
            self.skills.len() > 20,
            "Garder les vingt compétences les plus utiles.",
        );
        add(
            self.experience.is_empty() && self.projects.is_empty(),
            "Ajouter un projet personnel, associatif ou scolaire.",
        );
        add(
            self.education.is_empty(),
            "Ajouter la formation, même en cours.",
        );
        add(
            all.iter()
                .any(|e| !good_date(&e.from) || !(good_date(&e.to) || fold(&e.to) == "en cours")),
            "Écrire les dates sous la forme MM/AAAA ou « en cours ».",
        );
        add(
            self.experience
                .iter()
                .chain(&self.projects)
                .any(|e| e.facts.is_empty()),
            "Décrire au moins un résultat par projet ou emploi.",
        );
        add(
            self.text().split_whitespace().count() > 700,
            "Raccourcir : viser une ou deux pages.",
        );
        let priv_words = [
            "date de naissance",
            "situation matrimoniale",
            "numero de cni",
            "religion",
        ];
        add(
            priv_words.iter().any(|w| fold(&self.text()).contains(w)),
            "Retirer les données personnelles inutiles.",
        );
        add(
            self.text().chars().any(|c| {
                matches!(c, '★' | '●' | '✔' | '│') || ('\u{1F300}'..='\u{1FAFF}').contains(&c)
            }),
            "Remplacer les symboles par du texte.",
        );
        r
    }
    /// Fichier Word simple, sans tableau, image, en-tête ni pied de page.
    pub fn docx(&self) -> Result<Vec<u8>, String> {
        docx(self.lines())
    }
}

/// Document Word A4 à partir de lignes typées ; sert au CV et aux lettres.
pub fn docx(lines: Vec<(Kind, String)>) -> Result<Vec<u8>, String> {
    let mut body = String::new();
    for (k, t) in lines {
        let style = match k {
            Kind::Name => "Title",
            Kind::Heading => "Heading1",
            Kind::Item => "Heading2",
            Kind::Bullet => "ListBullet",
            _ => "Normal",
        };
        body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", xml(&t)));
    }
    let doc = format!("{HEAD}<w:document {NS}><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"567\" w:footer=\"567\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>");
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    let opt = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let files: [(&str, &str); 6] = [
        ("[Content_Types].xml", TYPES),
        ("_rels/.rels", RELS),
        ("word/document.xml", &doc),
        ("word/styles.xml", STYLES),
        ("word/numbering.xml", NUMBERING),
        ("word/_rels/document.xml.rels", DOC_RELS),
    ];
    for (n, c) in files {
        z.start_file(n, opt).map_err(|e| e.to_string())?;
        z.write_all(c.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Coverage {
    pub percent: Option<u32>,
    pub found: Vec<String>,
    pub missing: Vec<String>,
}
fn good_date(s: &str) -> bool {
    s.split_once('/').is_some_and(|(m, y)| {
        m.len() == 2
            && m.parse::<u8>().is_ok_and(|m| (1..=12).contains(&m))
            && y.len() == 4
            && y.parse::<u16>().is_ok_and(|y| (1950..2100).contains(&y))
    })
}
fn xml(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .fold(String::new(), |mut o, c| {
            match c {
                '&' => o.push_str("&amp;"),
                '<' => o.push_str("&lt;"),
                '>' => o.push_str("&gt;"),
                _ => o.push(c),
            }
            o
        })
}
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
const TYPES: &str = include_str!("docx/types.xml");
const RELS: &str = include_str!("docx/rels.xml");
const DOC_RELS: &str = include_str!("docx/doc_rels.xml");
const STYLES: &str = include_str!("docx/styles.xml");
const NUMBERING: &str = include_str!("docx/numbering.xml");
