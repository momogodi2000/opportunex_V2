//! Service de dons : seul endroit où vivent les clés GeniusPay. API V2, page de paiement
//! hébergée (Mobile Money et carte). L'application de bureau ne parle qu'à ce service.
#![forbid(unsafe_code)]
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use ed25519_dalek::{Signer, SigningKey};
use hmac::{Hmac, Mac};
use opportunex_core::donation::{accepted, currency, minor_units, Receipt};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub struct Config {
    pub gateway: String,
    pub secret_key: String,
    pub webhook_secret: String,
    pub checkout_hosts: Vec<String>,
    pub environment: String,
    pub beneficiary: String,
    pub receipt_key: SigningKey,
}
pub struct App {
    cfg: Config,
    db: Mutex<Connection>,
    http: reqwest::Client,
}
type Shared = State<Arc<App>>;
type Reply = (StatusCode, Json<Value>);

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
fn reply(c: StatusCode, v: Value) -> Reply {
    (c, Json(v))
}
fn fail(c: StatusCode, m: &str) -> Reply {
    reply(c, json!({ "erreur": m }))
}

impl App {
    pub fn new(cfg: Config, db: Connection) -> rusqlite::Result<Arc<Self>> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS don(
            id TEXT PRIMARY KEY, amount INTEGER NOT NULL, country TEXT NOT NULL, state TEXT NOT NULL,
            reference TEXT UNIQUE NOT NULL, created_at INTEGER NOT NULL, paid_at INTEGER);
          CREATE TABLE IF NOT EXISTS avis(empreinte TEXT PRIMARY KEY, recu_le INTEGER NOT NULL);")?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("client http");
        Ok(Arc::new(App {
            cfg,
            db: Mutex::new(db),
            http,
        }))
    }
    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }
}
pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .route("/v1/dons", post(create))
        .route("/v1/dons/{id}", get(status))
        .route("/v1/avis/geniuspay", post(webhook))
        .route("/v1/transparence", get(transparency))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .with_state(app)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewDonation {
    #[serde(default)]
    pub app: Option<String>,
    pub id: uuid::Uuid,
    pub montant: u32,
    pub pays: String,
}

fn internal() -> Reply {
    fail(StatusCode::INTERNAL_SERVER_ERROR, "erreur interne")
}

/// Le même identifiant sert de clé d'idempotence : un double clic ou une coupure ne crée
/// jamais un second paiement, et redonne un lien valable quinze minutes.
async fn create(State(app): Shared, Json(d): Json<NewDonation>) -> Reply {
    if d.app.as_deref().is_some_and(|name| name != "opportunex") {
        return fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            "application non prise en charge",
        );
    }
    let Some(money) = currency(&d.pays) else {
        return fail(StatusCode::UNPROCESSABLE_ENTITY, "pays non pris en charge");
    };
    if !accepted(d.montant, &d.pays) {
        return fail(StatusCode::UNPROCESSABLE_ENTITY, "montant hors limites");
    }
    let id = d.id.to_string();
    let reference = format!("OPX-{}", d.id.simple());
    if app.db().execute(
        "INSERT OR IGNORE INTO don(id,amount,country,state,reference,created_at) VALUES(?,?,?,'creation',?,?)",
        params![id, d.montant, d.pays, reference, now()],
    ).is_err() {
        return internal();
    }
    let row = app.db().query_row(
        "SELECT amount,country,state FROM don WHERE id=?",
        [&id],
        |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        },
    );
    let Ok((amount, country, state)) = row else {
        return internal();
    };
    if amount != d.montant || country != d.pays {
        return fail(
            StatusCode::CONFLICT,
            "identifiant déjà utilisé avec un autre montant",
        );
    }
    if matches!(
        state.as_str(),
        "recu" | "rembourse" | "echoue" | "annule" | "expire"
    ) {
        return reply(StatusCode::OK, json!({ "id": id, "etat": state }));
    }
    let sent = app
        .http
        .post(format!("{}/payments/initiate", app.cfg.gateway))
        .bearer_auth(&app.cfg.secret_key)
        .json(&json!({
            "reference": reference, "amount": minor_units(amount, money), "currency": money, "country_code": country,
            "idempotency_key": id, "metadata": { "don_id": id },
        }))
        .send()
        .await;
    // Un refus est noté avec le message du prestataire, jamais avec une clé.
    let body: Option<Value> = match sent {
        Ok(r) if r.status().is_success() => r.json().await.ok(),
        Ok(r) => {
            let status = r.status();
            let text = r.text().await.unwrap_or_default();
            let text: String = text.chars().take(400).collect();
            eprintln!("GeniusPay a refusé la création : {status} {text}");
            None
        }
        Err(e) => {
            eprintln!("GeniusPay injoignable : {}", e.without_url());
            None
        }
    };
    let link = body
        .as_ref()
        .filter(|b| b["reference"] == reference.as_str())
        .and_then(|b| b["checkout_url"].as_str())
        .filter(|l| app.trusted(l));
    if body.is_some() && link.is_none() {
        let host = body
            .as_ref()
            .and_then(|b| b["checkout_url"].as_str())
            .and_then(|l| url::Url::parse(l).ok())
            .and_then(|u| u.host_str().map(str::to_string));
        eprintln!(
            "réponse GeniusPay écartée : référence différente ou page de paiement non admise ({host:?})"
        );
    }
    let next = if link.is_some() {
        "en_cours"
    } else {
        "a_verifier"
    };
    if app
        .db()
        .execute("UPDATE don SET state=? WHERE id=?", params![next, id])
        .is_err()
    {
        return internal();
    }
    match link {
        Some(l) => reply(
            StatusCode::CREATED,
            json!({ "id": id, "lien": l, "etat": next }),
        ),
        None => fail(
            StatusCode::BAD_GATEWAY,
            "le service de paiement ne répond pas ; aucun débit n'est confirmé",
        ),
    }
}
impl App {
    fn trusted(&self, link: &str) -> bool {
        url::Url::parse(link).is_ok_and(|u| {
            u.scheme() == "https"
                && u.host_str().is_some_and(|h| {
                    h == "geniuspay.ci"
                        || h.ends_with(".geniuspay.ci")
                        || self.cfg.checkout_hosts.iter().any(|x| x == h)
                })
        })
    }
}
fn good_reference(r: &str) -> bool {
    r.len() <= 64 && r.len() >= 4 && r.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}
/// En-tête « t=…,v1=… » : HMAC-SHA256(t + "." + corps brut), cinq minutes au plus.
pub fn check_signature(secret: &str, header: &str, timestamp: &str, body: &[u8], now: i64) -> bool {
    let part = |name: &str| {
        header
            .split(',')
            .filter_map(|p| p.trim().split_once('='))
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v)
    };
    let (Some(t), Some(sig)) = (part("t"), part("v1")) else {
        return false;
    };
    let Ok(at) = t.parse::<i64>() else {
        return false;
    };
    if secret.is_empty() || t != timestamp.trim() || now.abs_diff(at) > 300 {
        return false;
    }
    let Ok(sig) = hex::decode(sig) else {
        return false;
    };
    let mut m = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).expect("clé");
    m.update(t.as_bytes());
    m.update(b".");
    m.update(body);
    m.verify_slice(&sig).is_ok()
}
async fn webhook(State(app): Shared, h: HeaderMap, body: Bytes) -> Reply {
    let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    let sig = get("x-geniuspay-signature");
    if !check_signature(
        &app.cfg.webhook_secret,
        sig,
        get("x-geniuspay-timestamp"),
        &body,
        now(),
    ) {
        return fail(StatusCode::UNAUTHORIZED, "signature refusée");
    }
    let delivery = match get("x-geniuspay-delivery") {
        "" => sig,
        d => d,
    };
    let seen = app
        .db()
        .query_row("SELECT 1 FROM avis WHERE empreinte=?", [delivery], |_| {
            Ok(())
        })
        .optional();
    if matches!(seen, Ok(Some(()))) {
        return reply(StatusCode::OK, json!({ "etat": "deja_recu" }));
    }
    // Live : « transaction_ref » ; Sandbox : « data.external_reference ».
    let Some(reference) = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| {
            v["transaction_ref"]
                .as_str()
                .or_else(|| v["data"]["external_reference"].as_str())
                .map(String::from)
        })
        .filter(|r| good_reference(r))
    else {
        return reply(StatusCode::OK, json!({ "etat": "ignore" }));
    };
    // L'avis n'est qu'un signal : l'état vient toujours d'une relecture chez GeniusPay.
    match refresh(&app, &reference).await {
        Ok(s) => {
            let _ = app.db().execute(
                "INSERT OR IGNORE INTO avis VALUES(?,?)",
                params![delivery, now()],
            );
            reply(StatusCode::OK, json!({ "etat": s }))
        }
        // 500 : GeniusPay renverra la notification.
        Err(e) => fail(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}
async fn refresh(app: &App, reference: &str) -> Result<String, &'static str> {
    let row = app
        .db()
        .query_row(
            "SELECT id,amount,state,country FROM don WHERE reference=?",
            [reference],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, u32>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        )
        .optional()
        .map_err(|_| "erreur interne")?;
    let Some((id, amount, state, country)) = row else {
        return Ok("inconnu".into());
    };
    let r = app
        .http
        .get(format!("{}/payments/{reference}", app.cfg.gateway))
        .bearer_auth(&app.cfg.secret_key)
        .send()
        .await
        .map_err(|_| "service injoignable")?;
    if !r.status().is_success() {
        return Err("service injoignable");
    }
    let v: Value = r.json().await.map_err(|_| "réponse illisible")?;
    let money = currency(&country).unwrap_or_default();
    let same = v["amount"].as_u64() == Some(minor_units(amount, money))
        && v["currency"].as_str() == Some(money)
        && v["reference"] == reference
        && v["environment"]
            .as_str()
            .is_none_or(|e| e == app.cfg.environment);
    let next = if !same {
        "a_verifier"
    } else {
        match v["status"].as_str().unwrap_or("") {
            "completed" => "recu",
            "refunded" | "partially_refunded" => "rembourse",
            "disputed" => "a_verifier",
            "failed" => "echoue",
            "cancelled" => "annule",
            "expired" => "expire",
            _ => "en_cours",
        }
    };
    // Un don reçu ne peut plus que devenir remboursé.
    if (state == "recu" && next != "rembourse") || state == "rembourse" {
        return Ok(state);
    }
    app.db().execute("UPDATE don SET state=?1, paid_at=CASE WHEN ?1='recu' THEN ?2 ELSE paid_at END WHERE id=?3", params![next, now(), id]).map_err(|_| "erreur interne")?;
    Ok(next.into())
}
#[derive(Serialize)]
struct Signed {
    recu: Receipt,
    signature: String,
}
async fn status(State(app): Shared, Path(id): Path<uuid::Uuid>) -> Reply {
    let id = id.to_string();
    let read = || {
        app.db()
            .query_row(
                "SELECT amount,state,paid_at,reference,country FROM don WHERE id=?",
                [&id],
                |r| {
                    Ok((
                        r.get::<_, u32>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()
    };
    let Ok(Some(mut d)) = read() else {
        return fail(StatusCode::NOT_FOUND, "don inconnu");
    };
    // En Live, remboursements et expirations n'envoient pas d'avis : on relit.
    if matches!(d.1.as_str(), "en_cours" | "a_verifier" | "recu") {
        let _ = refresh(&app, &d.3).await;
        if let Ok(Some(n)) = read() {
            d = n
        }
    }
    let signed = (d.1 == "recu").then(|| {
        let recu = Receipt {
            donation: id.clone(),
            amount: d.0,
            currency: currency(&d.4).unwrap_or_default().into(),
            paid_at: d.2.unwrap_or(0),
            beneficiary: app.cfg.beneficiary.clone(),
        };
        let signature = hex::encode(app.cfg.receipt_key.sign(&recu.bytes()).to_bytes());
        Signed { recu, signature }
    });
    reply(
        StatusCode::OK,
        json!({ "id": id, "etat": d.1, "recu": signed }),
    )
}
/// Totaux publics, sans aucune donnée de donateur.
async fn transparency(State(app): Shared) -> Reply {
    // Les francs CFA XAF et XOF ont la même parité. Les euros sont comptés à part : aucun
    // taux n'est appliqué.
    let euro = "country IN ('FR','BE','DE','IT','ES','LU')";
    let r = app.db().query_row(
        &format!(
            "SELECT count(*), coalesce(sum(CASE WHEN {euro} THEN 0 ELSE amount END),0),
                    coalesce(sum(CASE WHEN {euro} THEN amount ELSE 0 END),0)
             FROM don WHERE state='recu'"
        ),
        [],
        |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        },
    );
    match r {
        Ok((n, t, e)) => reply(
            StatusCode::OK,
            json!({ "dons_recus": n, "total": t, "devise": "FCFA", "total_eur": e }),
        ),
        Err(_) => internal(),
    }
}
