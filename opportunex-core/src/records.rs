//! Carnet hors ligne : tâches, rendez-vous, notes, contacts, dépenses, certifications,
//! objectifs, projets… Chaque genre a ses champs ; tout est saisi par la personne,
//! rangé dans la base chiffrée et cherchable sans réseau.
use crate::{
    store::Store,
    veille::{self, VeilleError},
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, VeilleError>;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "type", content = "options", rename_all = "lowercase")]
pub enum Field {
    Text,
    Long,
    Date,
    Time,
    Number,
    Url,
    Choice(&'static [&'static str]),
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Kind {
    pub id: &'static str,
    pub group: &'static str,
    pub fields: &'static [(&'static str, Field)],
}

use Field::{Choice, Date, Long, Number, Text, Time, Url};

const YES_NO: &[&str] = &["no", "yes"];

const CURRENCIES: &[&str] = &["XAF", "EUR", "USD", "XOF", "GBP", "CAD"];

pub const KINDS: [Kind; 22] = [
    Kind {
        id: "task",
        group: "desk",
        fields: &[
            ("due", Date),
            ("priority", Choice(&["medium", "high", "low"])),
            ("done", Choice(YES_NO)),
            ("details", Long),
        ],
    },
    Kind {
        id: "event",
        group: "desk",
        fields: &[
            ("date", Date),
            ("time", Time),
            (
                "type",
                Choice(&["interview", "followup", "deadline", "academic", "other"]),
            ),
            ("repeat", Choice(&["none", "weekly", "monthly", "yearly"])),
            ("place", Text),
            ("details", Long),
        ],
    },
    Kind {
        id: "note",
        group: "desk",
        fields: &[("tags", Text), ("body", Long)],
    },
    Kind {
        id: "contact",
        group: "desk",
        fields: &[
            ("role", Choice(&["referee", "recruiter", "mentor", "other"])),
            ("organisation", Text),
            ("email", Text),
            ("phone", Text),
            ("details", Long),
        ],
    },
    Kind {
        id: "expense",
        group: "desk",
        fields: &[
            ("date", Date),
            ("amount", Number),
            (
                "currency",
                Choice(&["XAF", "EUR", "USD", "XOF", "GBP", "CAD"]),
            ),
            (
                "category",
                Choice(&[
                    "application",
                    "documents",
                    "travel",
                    "training",
                    "relocation",
                    "other",
                ]),
            ),
            ("details", Long),
        ],
    },
    Kind {
        id: "goal",
        group: "career",
        fields: &[
            ("target", Date),
            ("progress", Number),
            ("done", Choice(YES_NO)),
            ("details", Long),
        ],
    },
    Kind {
        id: "certification",
        group: "career",
        fields: &[
            ("issuer", Text),
            ("obtained", Date),
            ("expires", Date),
            ("proof", Url),
            ("details", Long),
        ],
    },
    Kind {
        id: "achievement",
        group: "career",
        fields: &[("date", Date), ("link", Url), ("details", Long)],
    },
    Kind {
        id: "journal",
        group: "career",
        fields: &[("date", Date), ("body", Long)],
    },
    Kind {
        id: "answer",
        group: "career",
        fields: &[
            ("situation", Long),
            ("task", Long),
            ("action", Long),
            ("result", Long),
            ("rating", Number),
            ("seconds", Number),
        ],
    },
    Kind {
        id: "prep",
        group: "career",
        fields: &[
            ("date", Date),
            ("time", Time),
            ("place", Text),
            ("documents", Long),
            ("travel", Long),
            ("outfit", Text),
            ("questions", Long),
        ],
    },
    Kind {
        id: "offer",
        group: "career",
        fields: &[
            ("organisation", Text),
            ("salary", Number),
            ("currency", Choice(CURRENCIES)),
            ("commute", Number),
            ("months", Number),
            ("learning", Number),
            ("details", Long),
        ],
    },
    Kind {
        id: "letter",
        group: "career",
        fields: &[("type", Choice(&crate::letters::TYPES)), ("body", Long)],
    },
    Kind {
        id: "idea",
        group: "projects",
        fields: &[
            (
                "stage",
                Choice(&["idea", "prototype", "launched", "growing"]),
            ),
            ("problem", Long),
            ("solution", Long),
            ("customers", Long),
            ("revenue", Long),
            ("next", Long),
        ],
    },
    Kind {
        id: "proposal",
        group: "projects",
        fields: &[
            ("client", Text),
            ("due", Date),
            ("stage", Choice(&["draft", "sent", "won", "lost"])),
            ("technical", Long),
            ("financial", Long),
        ],
    },
    Kind {
        id: "research",
        group: "projects",
        fields: &[
            (
                "type",
                Choice(&["project", "publication", "conference", "collaboration"]),
            ),
            ("date", Date),
            ("link", Url),
            ("details", Long),
        ],
    },
    Kind {
        id: "organisation",
        group: "projects",
        fields: &[
            ("sector", Text),
            ("country", Text),
            ("website", Url),
            ("followed", Choice(YES_NO)),
            ("details", Long),
        ],
    },
    Kind {
        id: "resource",
        group: "projects",
        fields: &[("link", Url), ("tags", Text), ("body", Long)],
    },
    // Travail indépendant. L'application note ce qui est déclaré ; elle ne manie aucun argent.
    Kind {
        id: "service",
        group: "freelance",
        fields: &[
            ("audience", Text),
            ("pitch", Long),
            ("proofs", Long),
            ("price", Text),
        ],
    },
    Kind {
        id: "quote",
        group: "freelance",
        fields: &[
            ("client", Text),
            ("date", Date),
            ("valid", Date),
            ("amount", Number),
            ("currency", Choice(CURRENCIES)),
            ("stage", Choice(&["draft", "sent", "won", "lost"])),
            ("deliverables", Long),
            ("schedule", Long),
            ("terms", Long),
        ],
    },
    Kind {
        id: "mission",
        group: "freelance",
        fields: &[
            ("client", Text),
            (
                "stage",
                Choice(&["prospect", "talks", "active", "delivered", "lost"]),
            ),
            ("due", Date),
            ("amount", Number),
            ("currency", Choice(CURRENCIES)),
            ("paid", Number),
            ("details", Long),
        ],
    },
    Kind {
        id: "report",
        group: "freelance",
        fields: &[
            ("client", Text),
            ("date", Date),
            ("work", Long),
            ("results", Long),
            ("reference", Choice(&["none", "asked", "received"])),
        ],
    },
];

pub fn kind(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub opportunity_id: Option<i64>,
    pub values: BTreeMap<String, String>,
    pub updated_at: i64,
}

impl Record {
    pub fn get(&self, field: &str) -> &str {
        self.values
            .get(field)
            .map(String::as_str)
            .unwrap_or_default()
    }
}

/// Jour calendaire `AAAA-MM-JJ` existant.
fn is_date(value: &str) -> bool {
    veille::day_number(value).is_some_and(|d| veille::date(d as u64 * 86_400) == value)
}

fn valid(field: Field, value: &str) -> bool {
    match field {
        Text => value.chars().count() <= 300,
        Long => value.chars().count() <= 20_000,
        Date => is_date(value),
        Time => value.split_once(':').is_some_and(|(h, m)| {
            h.len() == 2
                && m.len() == 2
                && h.parse::<u8>().is_ok_and(|h| h < 24)
                && m.parse::<u8>().is_ok_and(|m| m < 60)
        }),
        Number => value
            .parse::<f64>()
            .is_ok_and(|n| n.is_finite() && (0.0..=1e12).contains(&n)),
        Url => {
            value.len() <= 500
                && url::Url::parse(value)
                    .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
        }
        Choice(options) => options.contains(&value),
    }
}

/// Crée (`id` nul) ou modifie. Les champs inconnus du genre ou mal écrits sont refusés.
pub fn save(store: &Store, mut r: Record, now: u64) -> Result<i64> {
    let kind = kind(&r.kind).ok_or(VeilleError::Invalid)?;
    r.title = r.title.trim().to_string();
    if r.title.is_empty() || r.title.chars().count() > 200 {
        return Err(VeilleError::Invalid);
    }
    for value in r.values.values_mut() {
        *value = value.trim().to_string();
    }
    r.values.retain(|_, v| !v.is_empty());
    let known = r.values.iter().all(|(name, value)| {
        kind.fields
            .iter()
            .any(|&(n, f)| n == name && valid(f, value))
    });
    if !known {
        return Err(VeilleError::Invalid);
    }
    let json = serde_json::to_string(&r.values).map_err(|_| VeilleError::Invalid)?;
    let text = r.values.values().cloned().collect::<Vec<_>>().join("\n");
    let tx = store.c.unchecked_transaction()?;
    let id = if r.id == 0 {
        tx.execute(
            "INSERT INTO record(kind,title,opportunity_id,data,updated_at) VALUES(?1,?2,?3,?4,?5)",
            params![r.kind, r.title, r.opportunity_id, json, now as i64],
        )?;
        tx.last_insert_rowid()
    } else {
        let n = tx.execute(
            "UPDATE record SET title=?3, opportunity_id=?4, data=?5, updated_at=?6
             WHERE id=?1 AND kind=?2",
            params![r.id, r.kind, r.title, r.opportunity_id, json, now as i64],
        )?;
        if n != 1 {
            return Err(VeilleError::Missing);
        }
        r.id
    };
    tx.execute("DELETE FROM record_fts WHERE rowid=?", [id])?;
    tx.execute(
        "INSERT INTO record_fts(rowid,title,body) VALUES(?1,?2,?3)",
        params![id, r.title, text],
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn remove(store: &Store, id: i64) -> Result<()> {
    let tx = store.c.unchecked_transaction()?;
    tx.execute("DELETE FROM record_fts WHERE rowid=?", [id])?;
    tx.execute("DELETE FROM record WHERE id=?", [id])?;
    tx.commit()?;
    Ok(())
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Record> {
    let data: String = r.get(4)?;
    Ok(Record {
        id: r.get(0)?,
        kind: r.get(1)?,
        title: r.get(2)?,
        opportunity_id: r.get(3)?,
        values: serde_json::from_str(&data).unwrap_or_default(),
        updated_at: r.get(5)?,
    })
}

const COLUMNS: &str = "record.id,kind,record.title,opportunity_id,data,updated_at";

/// Fiches d'un genre (ou de tous si vide), filtrées par mots si `query` en contient.
/// Un mot incomplet trouve aussi les mots qui commencent ainsi.
pub fn list(store: &Store, kind: &str, query: &str) -> Result<Vec<Record>> {
    let words = crate::text::words(query)
        .iter()
        .map(|w| format!("\"{w}\"*"))
        .collect::<Vec<_>>()
        .join(" ");
    let (sql, first) = if words.is_empty() {
        (
            format!("SELECT {COLUMNS} FROM record WHERE ?1='' AND (?2='' OR kind=?2) ORDER BY updated_at DESC, record.id DESC"),
            String::new(),
        )
    } else {
        (
            format!("SELECT {COLUMNS} FROM record_fts JOIN record ON record.id=record_fts.rowid WHERE record_fts MATCH ?1 AND (?2='' OR kind=?2) ORDER BY rank"),
            words,
        )
    };
    let mut q = store.c.prepare(&sql)?;
    let rows = q.query_map(params![first, kind], row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get(store: &Store, id: i64) -> Result<Record> {
    store
        .c
        .query_row(
            &format!("SELECT {COLUMNS} FROM record WHERE id=?"),
            [id],
            row,
        )
        .optional()?
        .ok_or(VeilleError::Missing)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub date: String,
    pub time: String,
    /// `task`, `event`, `certification`, `goal`, `proposal`, `closing`, `document`.
    pub kind: String,
    pub title: String,
    pub record_id: Option<i64>,
    pub opportunity_id: Option<i64>,
}

/// Occurrences d'un rendez-vous répété entre deux jours (bornes comprises).
fn occurrences(first: &str, repeat: &str, from: i64, to: i64) -> Vec<String> {
    let Some(start) = veille::day_number(first) else {
        return vec![];
    };
    let parts: Vec<u32> = first.split('-').filter_map(|p| p.parse().ok()).collect();
    let [year, month, day] = parts[..] else {
        return vec![];
    };
    let mut out = vec![];
    for n in 0..1000u32 {
        let date = match repeat {
            "weekly" => veille::date((start + i64::from(n) * 7) as u64 * 86_400),
            "monthly" => {
                let m = month - 1 + n;
                format!("{}-{:02}-{day:02}", year + m / 12, m % 12 + 1)
            }
            "yearly" => format!("{}-{month:02}-{day:02}", year + n),
            _ => first.to_string(),
        };
        let once = !matches!(repeat, "weekly" | "monthly" | "yearly");
        // Un 31 ou un 29 février absent ce mois-là est sauté, jamais déplacé.
        if is_date(&date) {
            let d = veille::day_number(&date).unwrap_or(i64::MAX);
            if d > to {
                break;
            }
            if d >= from {
                out.push(date);
            }
        }
        if once {
            break;
        }
    }
    out
}

/// Tout ce qui a une date entre `from` et `to` : saisies personnelles, expirations de
/// documents et clôtures des annonces suivies.
pub fn agenda(store: &Store, from: &str, to: &str, now: u64) -> Result<Vec<Entry>> {
    let (Some(a), Some(b)) = (veille::day_number(from), veille::day_number(to)) else {
        return Err(VeilleError::Invalid);
    };
    if b < a || b - a > 1100 {
        return Err(VeilleError::Invalid);
    }
    let mut out = vec![];
    for r in list(store, "", "")? {
        let field = match r.kind.as_str() {
            "task" | "proposal" | "mission" => "due",
            "event" => "date",
            "goal" => "target",
            "certification" => "expires",
            _ => continue,
        };
        if r.get("done") == "yes" || matches!(r.get("stage"), "won" | "lost" | "delivered") {
            continue;
        }
        for date in occurrences(r.get(field), r.get("repeat"), a, b) {
            out.push(Entry {
                date,
                time: r.get("time").to_string(),
                kind: r.kind.clone(),
                title: r.title.clone(),
                record_id: Some(r.id),
                opportunity_id: r.opportunity_id,
            });
        }
    }
    let inside = |date: &str| veille::day_number(date).is_some_and(|d| d >= a && d <= b);
    for d in crate::vaultdocs::list(store, "")? {
        if let Some(date) = d.expires.filter(|d| inside(d)) {
            out.push(Entry {
                date,
                time: String::new(),
                kind: "document".into(),
                title: d.title,
                record_id: None,
                opportunity_id: None,
            });
        }
    }
    for (opportunity, title, date) in crate::dossier::dues(store)? {
        if inside(&date) {
            out.push(Entry {
                date,
                time: String::new(),
                kind: "personal".into(),
                title,
                record_id: None,
                opportunity_id: Some(opportunity),
            });
        }
    }
    for t in veille::tracked(store, now)? {
        if let Some(date) = t.item.deadline.filter(|d| inside(d)) {
            out.push(Entry {
                date,
                time: String::new(),
                kind: "closing".into(),
                title: t.item.title,
                record_id: None,
                opportunity_id: Some(t.item.id),
            });
        }
    }
    out.sort_by(|x, y| (&x.date, &x.time, &x.title).cmp(&(&y.date, &y.time, &y.title)));
    Ok(out)
}

fn ics_text(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace(['\r', '\n'], " ")
}

/// Lignes d'au plus 75 octets, suite précédée d'une espace (RFC 5545).
fn fold_line(line: &str, out: &mut String) {
    let mut length = 0;
    for c in line.chars() {
        if length + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            length = 1;
        }
        out.push(c);
        length += c.len_utf8();
    }
    out.push_str("\r\n");
}

/// Calendrier iCalendar (EF-12.10). Les heures sont locales, sans fuseau.
pub fn ics(entries: &[Entry], now: u64) -> String {
    let stamp = veille::date(now).replace('-', "");
    let mut out = String::from(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//ETS Monthe Network//Opportunex//FR\r\n",
    );
    for (i, e) in entries.iter().enumerate() {
        let day = e.date.replace('-', "");
        let start = if e.time.is_empty() {
            format!("DTSTART;VALUE=DATE:{day}")
        } else {
            format!("DTSTART:{day}T{}00", e.time.replace(':', ""))
        };
        let id = e.record_id.or(e.opportunity_id).unwrap_or(i as i64);
        for line in [
            "BEGIN:VEVENT".to_string(),
            format!("UID:{}-{id}-{day}@opportunex", e.kind),
            format!("DTSTAMP:{stamp}T000000Z"),
            start,
            format!("SUMMARY:{}", ics_text(&e.title)),
            "END:VEVENT".to_string(),
        ] {
            fold_line(&line, &mut out);
        }
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}
