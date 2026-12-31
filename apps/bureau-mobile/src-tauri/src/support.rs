//! Dons : l'application demande au service de dons une page GeniusPay et vérifie le reçu
//! signé. Aucune clé de paiement n'est présente sur l'appareil.
use crate::{work::with, App, Failure};
use opportunex_core::{
    ai::parse_env,
    donation::{self, Gift, Service, ServiceError, COUNTRIES},
};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, State};

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

/// Opens only the official download or donation page; GeniusPay secrets remain on the portal.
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

fn service(handle: &AppHandle) -> Result<Option<Service>> {
    let text = std::fs::read_to_string(crate::assistant::file(handle)?).unwrap_or_default();
    Ok(Service::from_env(&crate::assistant::with_built_in(
        parse_env(&text),
    )))
}

fn failed(e: ServiceError) -> Failure {
    Failure::code(match e {
        ServiceError::Unreachable => "giftdown",
        ServiceError::Refused => "giftrefused",
        ServiceError::Receipt => "giftreceipt",
    })
}

#[derive(Serialize)]
pub struct View {
    open: bool,
    countries: [(&'static str, &'static str); 18],
    gifts: Vec<Gift>,
}

#[tauri::command]
pub fn gift_view(app: Shared<'_>, handle: AppHandle) -> Result<View> {
    let open = service(&handle)?.is_some();
    with(&app, |s| {
        Ok(View {
            open,
            countries: COUNTRIES,
            gifts: donation::list(&s.store).map_err(|_| Failure::code("database"))?,
        })
    })
}

/// `gift` vide crée un don ; sinon on rouvre la page de paiement du même don.
#[tauri::command]
pub async fn gift_pay(
    app: Shared<'_>,
    handle: AppHandle,
    gift: String,
    amount: u32,
    country: String,
) -> Result<()> {
    let service = service(&handle)?.ok_or_else(|| Failure::code("giftclosed"))?;
    crate::blocking(app, move |a| {
        let (id, amount, country) = with(a, |s| {
            if gift.is_empty() {
                let id = uuid::Uuid::new_v4().to_string();
                donation::add(&s.store, &id, amount, &country, crate::now())
                    .map_err(|_| Failure::code("giftamount"))?;
                Ok((id, amount, country))
            } else {
                donation::list(&s.store)
                    .map_err(|_| Failure::code("database"))?
                    .into_iter()
                    .find(|g| g.id == gift)
                    .map(|g| (g.id, g.amount, g.country))
                    .ok_or_else(|| Failure::code("input"))
            }
        })?;
        let Some(link) = service.start(&id, amount, &country).map_err(failed)? else {
            return Ok(());
        };
        with(a, |s| {
            donation::record(&s.store, &id, donation::State::EnCours, None)
                .map_err(|_| Failure::code("database"))
        })?;
        crate::work::open_url(&link)
    })
    .await
}

#[tauri::command]
pub async fn gift_check(app: Shared<'_>, handle: AppHandle, gift: String) -> Result<()> {
    let service = service(&handle)?.ok_or_else(|| Failure::code("giftclosed"))?;
    crate::blocking(app, move |a| {
        let known = with(a, |s| {
            donation::list(&s.store)
                .map_err(|_| Failure::code("database"))?
                .into_iter()
                .find(|g| g.id == gift)
                .ok_or_else(|| Failure::code("input"))
        })?;
        let (state, receipt) = service.check(&known).map_err(failed)?;
        with(a, |s| {
            donation::record(&s.store, &known.id, state, receipt)
                .map_err(|_| Failure::code("database"))
        })
    })
    .await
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
