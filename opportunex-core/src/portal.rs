//! Dons et demandes d'assistance envoyés au portail officiel, seulement quand la personne
//! le demande. Aucun moyen de paiement ni secret ici : le portail fait tout.
use crate::{donation, donation::State, update};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{io::Read, time::Duration};
use url::Url;

const MAX_ANSWER: u64 = 64 * 1024;
pub const MAX_FILES: usize = 2;
/// Total des pièces jointes, avant encodage.
pub const MAX_FILES_BYTES: usize = 2 * 1024 * 1024;
const CATEGORIES: [&str; 8] = [
    "general", "install", "update", "bug", "payment", "feature", "security", "info",
];

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum PortalError {
    #[error("portail injoignable")]
    Down,
    #[error("saisie refusée")]
    Input,
    #[error("trop de demandes")]
    Busy,
    #[error("service fermé")]
    Closed,
    #[error("demande déjà enregistrée autrement")]
    Conflict,
    #[error("réponse du portail refusée")]
    Answer,
    #[error("pièce jointe refusée")]
    Attachment,
    #[error("pièces jointes trop lourdes")]
    TooLarge,
}
impl PortalError {
    pub fn code(&self) -> &'static str {
        match self {
            PortalError::Down => "portaldown",
            PortalError::Input => "portalinput",
            PortalError::Busy => "portalbusy",
            PortalError::Closed => "portalclosed",
            PortalError::Conflict => "portalconflict",
            PortalError::Answer => "portalanswer",
            PortalError::Attachment => "portalattachment",
            PortalError::TooLarge => "portaltoolarge",
        }
    }
}

/// Montants acceptés par le portail selon le pays, en unités entières.
pub fn limits(country: &str) -> Option<(u32, u32)> {
    match donation::currency(country) {
        "XAF" | "XOF" => Some((200, 500_000)),
        "EUR" => Some((1, 750)),
        _ => None,
    }
}

/// La page de paiement ne s'ouvre que chez le prestataire du portail, en HTTPS.
pub fn trusted_checkout(address: &str) -> bool {
    Url::parse(address).is_ok_and(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
            && u.host_str()
                .is_some_and(|h| h == "geniuspay.ci" || h.ends_with(".geniuspay.ci"))
    })
}

/// Le code d'un refus 400 distingue les pièces jointes du reste de la saisie.
fn refusal(response: reqwest::blocking::Response) -> PortalError {
    let mut bytes = vec![];
    let _ = response.take(MAX_ANSWER).read_to_end(&mut bytes);
    match serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|v| v["error"].as_str().map(str::to_owned))
        .as_deref()
    {
        Some("invalid_attachment") => PortalError::Attachment,
        Some("too_large") => PortalError::TooLarge,
        _ => PortalError::Input,
    }
}

fn call(base: &Url, path: &str, body: Option<&Value>) -> Result<Value, PortalError> {
    let https_only = base.scheme() == "https";
    let client = Client::builder()
        .user_agent(concat!("Opportunex/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        // Laisse le temps d'envoyer les pièces jointes sur un réseau lent.
        .timeout(Duration::from_secs(120))
        .https_only(https_only)
        // Un envoi ne suit jamais une redirection.
        .redirect(Policy::none())
        .build()
        .map_err(|_| PortalError::Down)?;
    let address = base.join(path).map_err(|_| PortalError::Input)?;
    let request = match body {
        Some(body) => client
            .post(address)
            .header("Content-Type", "application/json")
            .body(body.to_string()),
        None => client.get(address),
    };
    let response = request.send().map_err(|_| PortalError::Down)?;
    let status = response.status().as_u16();
    match status {
        200 | 201 => {}
        413 => return Err(PortalError::TooLarge),
        400 => return Err(refusal(response)),
        415 | 422 => return Err(PortalError::Input),
        409 => return Err(PortalError::Conflict),
        429 => return Err(PortalError::Busy),
        503 => return Err(PortalError::Closed),
        _ => return Err(PortalError::Down),
    }
    let mut bytes = vec![];
    response
        .take(MAX_ANSWER + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| PortalError::Down)?;
    if bytes.len() as u64 > MAX_ANSWER {
        return Err(PortalError::Answer);
    }
    serde_json::from_slice(&bytes).map_err(|_| PortalError::Answer)
}

#[derive(Debug, Clone, Copy)]
pub struct Donation<'a> {
    /// UUID v4, repris tel quel à chaque nouvel essai.
    pub id: &'a str,
    pub amount: u32,
    pub country: &'a str,
    /// Facultative, pour le reçu envoyé par le portail ; vide si non donnée.
    pub email: &'a str,
    pub locale: &'a str,
}

#[derive(Debug, PartialEq)]
pub struct Status {
    pub state: State,
    pub receipt: Option<donation::Receipt>,
    /// Page de paiement vérifiée, à la création seulement.
    pub checkout: Option<String>,
}

#[derive(Deserialize)]
struct Answer {
    id: String,
    etat: State,
    montant: u32,
    pays: String,
    devise: String,
    recu: Option<Signed>,
    lien: Option<String>,
}
#[derive(Deserialize)]
struct Signed {
    recu: donation::Receipt,
}

fn status(value: Value, asked: Donation) -> Result<Status, PortalError> {
    let a: Answer = serde_json::from_value(value).map_err(|_| PortalError::Answer)?;
    if a.id != asked.id
        || a.montant != asked.amount
        || a.pays != asked.country
        || a.devise != donation::currency(asked.country)
        || a.lien.as_deref().is_some_and(|l| !trusted_checkout(l))
    {
        return Err(PortalError::Answer);
    }
    let receipt = a.recu.map(|s| s.recu).filter(|r| {
        a.etat == State::Recu
            && r.donation == asked.id
            && r.amount == asked.amount
            && r.currency == a.devise
    });
    Ok(Status {
        state: a.etat,
        receipt,
        checkout: a.lien,
    })
}

/// Crée le paiement (ou le reprend : même identifiant, même paiement).
pub fn donate(base: &Url, gift: Donation) -> Result<Status, PortalError> {
    let in_bounds =
        limits(gift.country).is_some_and(|(min, max)| (min..=max).contains(&gift.amount));
    let address = gift.email.trim();
    if !in_bounds || !(address.is_empty() || email(address)) || !matches!(gift.locale, "fr" | "en")
    {
        return Err(PortalError::Input);
    }
    let mut body = json!({"id": gift.id, "app": update::APP, "montant": gift.amount,
        "pays": gift.country, "locale": gift.locale});
    if !address.is_empty() {
        body["email"] = address.into();
    }
    status(call(base, "/api/v1/dons", Some(&body))?, gift)
}

/// État réel lu chez le portail : un retour du navigateur ne prouve rien.
pub fn donation_status(base: &Url, gift: Donation) -> Result<Status, PortalError> {
    if !gift.id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return Err(PortalError::Input);
    }
    status(
        call(base, &format!("/api/v1/dons/{}", gift.id), None)?,
        gift,
    )
}

#[derive(Debug, Clone, Deserialize)]
pub struct Ticket {
    pub id: String,
    pub category: String,
    pub email: String,
    #[serde(default)]
    pub name: String,
    pub subject: String,
    pub message: String,
    pub locale: String,
    /// Seulement les fichiers choisis par la personne.
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub data: Vec<u8>,
}

impl Attachment {
    /// Type déduit du nom et confirmé par le contenu : PNG, JPEG, PDF ou texte UTF-8.
    fn kind(&self) -> Option<&'static str> {
        let name = &self.name;
        let plain = !name.is_empty()
            && name.chars().count() <= 100
            && !name.starts_with('.')
            && !name.chars().any(|c| c.is_control() || "/\\:".contains(c));
        let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
        let d = self.data.as_slice();
        let (kind, ok) = match extension.as_str() {
            "png" => ("image/png", d.starts_with(b"\x89PNG\r\n\x1a\n")),
            "jpg" | "jpeg" => ("image/jpeg", d.starts_with(&[0xff, 0xd8, 0xff])),
            "pdf" => ("application/pdf", d.starts_with(b"%PDF-")),
            "txt" | "log" => (
                "text/plain",
                !d.contains(&0) && std::str::from_utf8(d).is_ok(),
            ),
            _ => return None,
        };
        (plain && ok && !d.is_empty()).then_some(kind)
    }
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct Reference {
    pub reference: String,
    pub status: String,
}

fn email(text: &str) -> bool {
    text.len() <= 254
        && !text.chars().any(|c| c.is_whitespace() || c.is_control())
        && text.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !domain.contains('@')
        })
}

/// Corps de la demande : rien d'autre que la saisie, la version, le système et, si la
/// personne l'a choisi, le diagnostic qu'elle a vu.
pub fn ticket_body(t: &Ticket, os: &str, diagnostics: Option<&str>) -> Result<Value, PortalError> {
    let length = |s: &str, min: usize, max: usize| (min..=max).contains(&s.trim().chars().count());
    if !CATEGORIES.contains(&t.category.as_str())
        || !matches!(t.locale.as_str(), "fr" | "en")
        || !matches!(os, "windows" | "linux")
        || !email(t.email.trim())
        || !length(&t.name, 0, 80)
        || !length(&t.subject, 3, 150)
        || !length(&t.message, 10, 5000)
        || diagnostics.is_some_and(|d| d.chars().count() > 4000)
    {
        return Err(PortalError::Input);
    }
    let mut body = json!({
        "id": t.id, "app": update::APP, "category": t.category, "email": t.email.trim(),
        "subject": t.subject.trim(), "message": t.message.trim(),
        "version": env!("CARGO_PKG_VERSION"), "os": os, "locale": t.locale,
    });
    if !t.name.trim().is_empty() {
        body["name"] = t.name.trim().into();
    }
    if let Some(d) = diagnostics {
        body["diagnostics"] = d.into();
    }
    if !t.attachments.is_empty() {
        if t.attachments.len() > MAX_FILES {
            return Err(PortalError::Attachment);
        }
        if t.attachments.iter().map(|a| a.data.len()).sum::<usize>() > MAX_FILES_BYTES {
            return Err(PortalError::TooLarge);
        }
        let files = t
            .attachments
            .iter()
            .map(|a| {
                let kind = a.kind().ok_or(PortalError::Attachment)?;
                Ok(json!({"name": a.name, "type": kind, "data": STANDARD.encode(&a.data)}))
            })
            .collect::<Result<Vec<_>, PortalError>>()?;
        body["attachments"] = files.into();
    }
    Ok(body)
}

pub fn send_ticket(base: &Url, body: &Value) -> Result<Reference, PortalError> {
    serde_json::from_value(call(base, "/api/v1/support/tickets", Some(body))?)
        .map_err(|_| PortalError::Answer)
}

/// Diagnostic facultatif : version, système et langue. Ni profil, ni CV, ni chemin, ni clé.
pub fn diagnostics(locale: &str) -> String {
    let locale = if locale == "en" { "en" } else { "fr" };
    format!(
        "Opportunex {}\nos={}\narch={}\nlocale={locale}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
    )
}
