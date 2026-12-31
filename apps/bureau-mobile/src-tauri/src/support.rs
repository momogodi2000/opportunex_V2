//! Soutien et assistance. Rien ne part sans un geste de la personne ; le paiement se fait
//! dans le navigateur et son état n'est lu que chez le portail officiel.
use crate::{work::with, App, Failure};
use opportunex_core::{
    donation::{self, Gift, HistoryError, State as GiftState},
    portal::{self, Donation, PortalError, Reference, Ticket},
    privacy, update,
};
use std::sync::Arc;
use tauri::State;

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

fn failed(e: PortalError) -> Failure {
    Failure::code(e.code())
}
fn history(e: HistoryError) -> Failure {
    Failure::code(match e {
        HistoryError::Storage => "database",
        HistoryError::Invalid => "portalinput",
    })
}
fn origin() -> Result<url::Url> {
    update::ORIGIN
        .parse()
        .map_err(|_| Failure::code("internal"))
}

/// Ouvre seulement la page officielle de téléchargement ou de don.
#[tauri::command]
pub fn portal_open(page: String) -> Result<()> {
    crate::work::open_url(portal_page(&page).ok_or_else(|| Failure::code("address"))?)
}

fn portal_page(page: &str) -> Option<&'static str> {
    Some(match page {
        "downloads" => "https://monthenetwork.com/fr/opportunex/download",
        "donate" => "https://monthenetwork.com/donate.html?app=opportunex",
        _ => return None,
    })
}

#[tauri::command]
pub fn gift_view(app: Shared<'_>) -> Result<Vec<Gift>> {
    with(&app, |s| donation::list(&s.store).map_err(history))
}

/// Crée ou reprend le paiement, puis ouvre la page de paiement vérifiée.
#[tauri::command]
pub async fn gift_pay(
    app: Shared<'_>,
    amount: u32,
    country: String,
    email: String,
    locale: String,
) -> Result<GiftState> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let new_id = uuid::Uuid::new_v4().to_string();
        let id = with(&app, |s| {
            let now = crate::now();
            let id = donation::prepare(&s.store, amount, &country, &new_id, now as i64)
                .map_err(history)?;
            let detail = format!("{amount} {}", donation::currency(&country));
            privacy::record(&s.store, "portal_donation", &detail, now)?;
            Ok(id)
        })?;
        let gift = Donation {
            id: &id,
            amount,
            country: &country,
            email: &email,
            locale: &locale,
        };
        let status = portal::donate(&origin()?, gift).map_err(failed)?;
        with(&app, |s| {
            donation::update(&s.store, &id, status.state, status.receipt.as_ref()).map_err(history)
        })?;
        if let Some(address) = &status.checkout {
            crate::work::open_url(address)?;
        }
        Ok(status.state)
    })
    .await
    .map_err(|_| crate::INTERNAL)?
}

#[tauri::command]
pub async fn gift_check(app: Shared<'_>, id: String) -> Result<GiftState> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let gift = with(&app, |s| donation::find(&s.store, &id).map_err(history))?
            .ok_or_else(|| Failure::code("input"))?;
        let asked = Donation {
            id: &gift.id,
            amount: gift.amount,
            country: &gift.country,
            email: "",
            locale: "fr",
        };
        let status = portal::donation_status(&origin()?, asked).map_err(failed)?;
        with(&app, |s| {
            donation::update(&s.store, &gift.id, status.state, status.receipt.as_ref())
                .map_err(history)
        })?;
        Ok(status.state)
    })
    .await
    .map_err(|_| crate::INTERNAL)?
}

/// Le texte exact qui serait joint, pour que la personne le lise avant.
#[tauri::command]
pub fn support_diagnostics(locale: String) -> String {
    portal::diagnostics(&locale)
}

#[tauri::command]
pub async fn support_send(app: Shared<'_>, ticket: Ticket, diagnostics: bool) -> Result<Reference> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        uuid::Uuid::parse_str(&ticket.id).map_err(|_| Failure::code("portalinput"))?;
        let text = diagnostics.then(|| portal::diagnostics(&ticket.locale));
        let body =
            portal::ticket_body(&ticket, std::env::consts::OS, text.as_deref()).map_err(failed)?;
        let sent = portal::send_ticket(&origin()?, &body).map_err(failed)?;
        // La demande est partie : un journal impossible à écrire ne doit pas le masquer.
        let _ = with(&app, |s| {
            let detail = format!("{} ({})", ticket.category, ticket.attachments.len());
            privacy::record(&s.store, "portal_ticket", &detail, crate::now())?;
            Ok(())
        });
        Ok(sent)
    })
    .await
    .map_err(|_| crate::INTERNAL)?
}

#[cfg(test)]
mod tests {
    #[test]
    fn seules_les_pages_officielles_s_ouvrent() {
        for page in ["downloads", "donate"] {
            let url = super::portal_page(page).unwrap();
            assert!(url.starts_with("https://monthenetwork.com/"));
        }
        assert_eq!(super::portal_page("https://ailleurs.example"), None);
    }
}
