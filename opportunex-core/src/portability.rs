//! Tableur XLSX et reprise d'un export JSON d'Opportunex (annonces, suivi et fiches).
use crate::{
    export::{SCHEMA, VERSION},
    records::{self, Record},
    store::Store,
    tracking::Status,
    veille::{self, Item},
};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{Cursor, Write},
};

fn xml(value: &str) -> String {
    value
        .chars()
        .filter(|&c| c >= ' ' || matches!(c, '\t' | '\n'))
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#;
const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
const BOOK: &str = r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Annonces" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
const BOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="2"><xf fontId="0"/><xf fontId="1" applyFont="1"/></cellXfs></styleSheet>"#;

/// Une feuille avec en-tête gras, figé et filtrable. Les valeurs sont du texte, jamais
/// des formules.
pub fn xlsx(items: &[Item]) -> Result<Vec<u8>, String> {
    let header = [
        "Titre",
        "Organisme",
        "Catégorie",
        "Date limite",
        "Adresse",
        "Lu le",
    ];
    let mut rows = String::new();
    let mut row = |number: usize, cells: [&str; 6], style: u8| {
        rows.push_str(&format!("<row r=\"{number}\">"));
        for (column, value) in cells.iter().enumerate() {
            let name = (b'A' + column as u8) as char;
            let value: String = value.chars().take(32_000).collect();
            rows.push_str(&format!(
                "<c r=\"{name}{number}\" s=\"{style}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                xml(&value)
            ));
        }
        rows.push_str("</row>");
    };
    row(1, header, 1);
    for (n, i) in items.iter().enumerate() {
        row(
            n + 2,
            [
                &i.title,
                &i.organisation,
                i.category.as_deref().unwrap_or_default(),
                i.deadline.as_deref().unwrap_or_default(),
                &i.url,
                &veille::date(i.checked_at.max(0) as u64),
            ],
            0,
        );
    }
    let sheet = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" state=\"frozen\"/></sheetView></sheetViews><cols><col min=\"1\" max=\"1\" width=\"60\" customWidth=\"1\"/><col min=\"2\" max=\"4\" width=\"18\" customWidth=\"1\"/><col min=\"5\" max=\"5\" width=\"60\" customWidth=\"1\"/><col min=\"6\" max=\"6\" width=\"12\" customWidth=\"1\"/></cols><sheetData>{rows}</sheetData><autoFilter ref=\"A1:F{}\"/></worksheet>",
        items.len() + 1
    );
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in [
        ("[Content_Types].xml", TYPES),
        ("_rels/.rels", RELS),
        ("xl/workbook.xml", BOOK),
        ("xl/_rels/workbook.xml.rels", BOOK_RELS),
        ("xl/styles.xml", STYLES),
        ("xl/worksheets/sheet1.xml", &sheet),
    ] {
        z.start_file(name, options).map_err(|e| e.to_string())?;
        z.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Imported {
    pub notices: u32,
    pub records: u32,
    /// Lignes refusées parce qu'invalides.
    pub skipped: u32,
}

/// Reprend `donnees.json` ou une sélection JSON. Rien d'existant n'est écrasé ; les
/// fichiers joints passent par la sauvegarde chiffrée, pas par cet import.
pub fn import(store: &Store, text: &str, now: u64) -> Result<Imported, &'static str> {
    let v: Value = serde_json::from_str(text).map_err(|_| "importfile")?;
    if v["schema"] != SCHEMA || v["version"] != VERSION {
        return Err("importfile");
    }
    let mut done = Imported::default();
    let mut ids = HashMap::new();
    for n in v["notices"].as_array().into_iter().flatten() {
        let field = |name: &str| n[name].as_str().unwrap_or_default();
        let known: i64 = store
            .c
            .query_row("SELECT count(*) FROM opportunity", [], |r| r.get(0))
            .map_err(|_| "database")?;
        let Ok(id) = veille::add_manual(
            store,
            field("url"),
            field("title"),
            field("organisation"),
            field("body"),
            now,
        ) else {
            done.skipped += 1;
            continue;
        };
        let after: i64 = store
            .c
            .query_row("SELECT count(*) FROM opportunity", [], |r| r.get(0))
            .map_err(|_| "database")?;
        done.notices += u32::from(after > known);
        if let Some(old) = n["id"].as_i64() {
            ids.insert(old, id);
        }
        if let Ok(status) = serde_json::from_value::<Status>(n["tracking"].clone()) {
            let status = serde_json::to_string(&status).map_err(|_| "database")?;
            let note: String = field("note").chars().take(1000).collect();
            store
                .c
                .execute(
                    "INSERT OR IGNORE INTO tracked(opportunity_id,status,note,updated_at) VALUES(?1,?2,?3,?4)",
                    rusqlite::params![id, status, note, now as i64],
                )
                .map_err(|_| "database")?;
        }
    }
    let existing = records::list(store, "", "").map_err(|_| "database")?;
    for r in v["records"].as_array().into_iter().flatten() {
        let Ok(mut record) = serde_json::from_value::<Record>(r.clone()) else {
            done.skipped += 1;
            continue;
        };
        record.id = 0;
        record.opportunity_id = record.opportunity_id.and_then(|old| ids.get(&old).copied());
        let duplicate = existing
            .iter()
            .any(|e| e.kind == record.kind && e.title == record.title && e.values == record.values);
        if duplicate {
            continue;
        }
        match records::save(store, record, now) {
            Ok(_) => done.records += 1,
            Err(_) => done.skipped += 1,
        }
    }
    Ok(done)
}
