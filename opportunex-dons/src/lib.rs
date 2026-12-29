//! Service de dons : seul endroit où vivent les clés GeniusPay.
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
use opportunex_core::donation::{Receipt, MAX, MIN};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub struct Config {
    pub gateway: String,
    pub public_key: String,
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
            id TEXT PRIMARY KEY, amount INTEGER NOT NULL, state TEXT NOT NULL, reference TEXT UNIQUE,
            checkout TEXT, created_at INTEGER NOT NULL, paid_at INTEGER);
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
    pub id: uuid::Uuid,
    pub montant: u32,
}

async fn create(State(app): Shared, Json(d): Json<NewDonation>) -> Reply {
    if !(MIN..=MAX).contains(&d.montant) {
        return fail(StatusCode::UNPROCESSABLE_ENTITY, "montant hors limites");
    }
    let id = d.id.to_string();
    let inserted = app.db().execute(
        "INSERT OR IGNORE INTO don(id,amount,state,created_at) VALUES(?,?,'creation',?)",
        params![id, d.montant, now()],
    );
    match inserted {
        Ok(1) => {}
        Ok(_) => {
            // Même identifiant : on rend le même lien, on ne crée jamais un second paiement.
            let row = app.db().query_row(
                "SELECT amount,checkout,state FROM don WHERE id=?",
                [&id],
                |r| {
                    Ok((
                        r.get::<_, u32>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            );
            return match row {
                Ok((a, _, _)) if a != d.montant => fail(
                    StatusCode::CONFLICT,
                    "identifiant déjà utilisé avec un autre montant",
                ),
                Ok((_, Some(l), s)) => {
                    reply(StatusCode::OK, json!({ "id": id, "lien": l, "etat": s }))
                }
                Ok((_, None, s)) => reply(StatusCode::ACCEPTED, json!({ "id": id, "etat": s })),
                Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "erreur interne"),
            };
        }
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "erreur interne"),
    }
    let sent = app.http.post(format!("{}/payments", app.cfg.gateway)).header("X-API-Key", &app.cfg.public_key)
        .json(&json!({ "amount": d.montant, "currency": "XOF", "description": "Don au projet libre Opportunex", "metadata": { "don_id": id } })).send().await;
    let body: Option<Value> = match sent {
        Ok(r) if r.status().is_success() => r.json().await.ok(),
        _ => None,
    };
    let link = body
        .as_ref()
        .and_then(|b| find(b, "checkout_url").or_else(|| find(b, "payment_url")))
        .and_then(Value::as_str)
        .filter(|l| app.trusted(l));
    let reference = body
        .as_ref()
        .and_then(|b| find(b, "reference"))
        .and_then(Value::as_str)
        .filter(|r| good_reference(r));
    match (link, reference) {
        (Some(l), Some(r)) => {
            let ok = app.db().execute(
                "UPDATE don SET reference=?,checkout=?,state='en_cours' WHERE id=?",
                params![r, l, id],
            );
            if ok.is_err() {
                return fail(StatusCode::INTERNAL_SERVER_ERROR, "erreur interne");
            }
            reply(
                StatusCode::CREATED,
                json!({ "id": id, "lien": l, "etat": "en_cours" }),
            )
        }
        _ => {
            let _ = app
                .db()
                .execute("UPDATE don SET state='a_verifier' WHERE id=?", [&id]);
            fail(
                StatusCode::BAD_GATEWAY,
                "le service de paiement ne répond pas ; aucun débit n'est confirmé",
            )
        }
    }
}
impl App {
    fn trusted(&self, link: &str) -> bool {
        url::Url::parse(link).is_ok_and(|u| {
            u.scheme() == "https"
                && u.host_str()
                    .is_some_and(|h| self.cfg.checkout_hosts.iter().any(|x| x == h))
        })
    }
}
fn good_reference(r: &str) -> bool {
    r.len() <= 64 && r.len() >= 4 && r.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}
/// Les réponses sont parfois rangées dans « data » ou « payment ».
fn find<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k).or_else(|| {
        ["data", "payment", "transaction"]
            .iter()
            .find_map(|w| v.get(w).and_then(|x| find(x, k)))
    })
}
/// Signature : HMAC-SHA256(horodatage + "." + corps brut), cinq minutes au plus.
pub fn check_signature(secret: &str, ts: &str, body: &[u8], sig: &str, now: i64) -> bool {
    let Ok(t) = ts.parse::<i64>() else {
        return false;
    };
    if secret.is_empty() || now.abs_diff(t) > 300 {
        return false;
    }
    let Ok(sig) = hex::decode(sig) else {
        return false;
    };
    let mut m = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).expect("clé");
    m.update(ts.as_bytes());
    m.update(b".");
    m.update(body);
    m.verify_slice(&sig).is_ok()
}
async fn webhook(State(app): Shared, h: HeaderMap, body: Bytes) -> Reply {
    let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    let sig = get("x-webhook-signature");
    if !check_signature(
        &app.cfg.webhook_secret,
        get("x-webhook-timestamp"),
        &body,
        sig,
        now(),
    ) {
        return fail(StatusCode::UNAUTHORIZED, "signature refusée");
    }
    let seen = app
        .db()
        .query_row("SELECT 1 FROM avis WHERE empreinte=?", [sig], |_| Ok(()))
        .optional();
    if matches!(seen, Ok(Some(()))) {
        return reply(StatusCode::OK, json!({ "etat": "deja_recu" }));
    }
    let Some(reference) = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| {
            find(&v, "reference")
                .and_then(Value::as_str)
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
                params![sig, now()],
            );
            reply(StatusCode::OK, json!({ "etat": s }))
        }
        Err(e) => fail(StatusCode::SERVICE_UNAVAILABLE, e),
    }
}
async fn refresh(app: &App, reference: &str) -> Result<String, &'static str> {
    let row = app
        .db()
        .query_row(
            "SELECT id,amount,state FROM don WHERE reference=?",
            [reference],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, u32>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|_| "erreur interne")?;
    let Some((id, amount, state)) = row else {
        return Ok("inconnu".into());
    };
    let r = app
        .http
        .get(format!("{}/payments/{reference}", app.cfg.gateway))
        .header("X-API-Key", &app.cfg.public_key)
        .send()
        .await
        .map_err(|_| "service injoignable")?;
    if !r.status().is_success() {
        return Err("service injoignable");
    }
    let v: Value = r.json().await.map_err(|_| "réponse illisible")?;
    let same = find(&v, "amount").and_then(Value::as_f64) == Some(amount as f64)
        && find(&v, "reference").and_then(Value::as_str) == Some(reference)
        && find(&v, "environment")
            .and_then(Value::as_str)
            .is_none_or(|e| e == app.cfg.environment)
        && find(&v, "metadata")
            .and_then(|m| m.get("don_id"))
            .and_then(Value::as_str)
            .is_none_or(|x| x == id);
    let next = if !same {
        "a_verifier"
    } else {
        match find(&v, "status").and_then(Value::as_str).unwrap_or("") {
            "completed" => "recu",
            "refunded" => "rembourse",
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
                "SELECT amount,state,paid_at,reference FROM don WHERE id=?",
                [&id],
                |r| {
                    Ok((
                        r.get::<_, u32>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                    ))
                },
            )
            .optional()
    };
    let Ok(Some(mut d)) = read() else {
        return fail(StatusCode::NOT_FOUND, "don inconnu");
    };
    if d.1 == "en_cours" {
        if let Some(r) = &d.3 {
            let _ = refresh(&app, r).await;
        }
        if let Ok(Some(n)) = read() {
            d = n
        }
    }
    let signed = (d.1 == "recu").then(|| {
        let recu = Receipt {
            donation: id.clone(),
            amount: d.0,
            currency: "XOF".into(),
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
    let r = app.db().query_row(
        "SELECT count(*),coalesce(sum(amount),0) FROM don WHERE state='recu'",
        [],
        |r| Ok((r.get::<_, u32>(0)?, r.get::<_, i64>(1)?)),
    );
    match r {
        Ok((n, t)) => reply(
            StatusCode::OK,
            json!({ "dons_recus": n, "total": t, "devise": "XOF" }),
        ),
        Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "erreur interne"),
    }
}
