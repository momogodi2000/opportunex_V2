use axum::{
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
    Json, Router,
};
use hmac::{Hmac, Mac};
use opportunex_core::donation::Receipt;
use opportunex_dons::{check_signature, now, router, App, Config};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
const SECRET: &str = "whsec_test";
#[derive(Default)]
struct Fake {
    calls: u32,
    status: String,
    amount: u32,
    currency: String,
    reference: String,
    link: String,
}
type F = Arc<Mutex<Fake>>;
async fn serve(r: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, r).await.unwrap() });
    format!("http://{a}")
}
/// Faux GeniusPay qui suit la forme du guide V3 (API /v2).
async fn setup() -> (String, F, ed25519_dalek::VerifyingKey) {
    let f: F = Arc::new(Mutex::new(Fake {
        status: "pending".into(),
        link: "https://pay.geniuspay.ci/checkout?token=TEST".into(),
        ..Default::default()
    }));
    let gw = Router::new()
        .route("/payments/initiate", post(|State(f): State<F>, h: HeaderMap, Json(b): Json<Value>| async move {
            assert_eq!(h["authorization"], "Bearer sk_sandbox_x");
            assert_eq!(b["idempotency_key"], b["metadata"]["don_id"]);
            let mut f = f.lock().unwrap();
            f.calls += 1;
            f.amount = b["amount"].as_u64().unwrap() as u32;
            f.currency = b["currency"].as_str().unwrap().into();
            f.reference = b["reference"].as_str().unwrap().into();
            Json(json!({ "transaction_id": "t-1", "reference": f.reference, "checkout_url": f.link, "status": "pending_checkout" }))
        }))
        .route("/payments/{r}", get(|State(f): State<F>, Path(r): Path<String>| async move {
            let f = f.lock().unwrap();
            Json(json!({ "reference": r, "amount": f.amount, "currency": f.currency, "status": f.status, "environment": "sandbox" }))
        }))
        .with_state(f.clone());
    let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
    let vk = key.verifying_key();
    let cfg = Config {
        gateway: serve(gw).await,
        secret_key: "sk_sandbox_x".into(),
        webhook_secret: SECRET.into(),
        checkout_hosts: vec![],
        environment: "sandbox".into(),
        beneficiary: "ETS Monthe Network".into(),
        receipt_key: key,
    };
    let app = App::new(cfg, rusqlite::Connection::open_in_memory().unwrap()).unwrap();
    (serve(router(app)).await, f, vk)
}
fn sign(ts: i64, body: &str) -> String {
    let mut m = Hmac::<sha2::Sha256>::new_from_slice(SECRET.as_bytes()).unwrap();
    m.update(format!("{ts}.{body}").as_bytes());
    format!("t={ts},v1={}", hex::encode(m.finalize().into_bytes()))
}
async fn notify(base: &str, body: &str, sig: &str, ts: i64) -> (u16, Value) {
    let r = reqwest::Client::new()
        .post(format!("{base}/v1/avis/geniuspay"))
        .header("x-geniuspay-signature", sig)
        .header("x-geniuspay-timestamp", ts)
        .body(body.to_string())
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap())
}
async fn give(base: &str, id: &str, m: u32) -> (u16, Value) {
    let r = reqwest::Client::new()
        .post(format!("{base}/v1/dons"))
        .json(&json!({ "id": id, "montant": m, "pays": "CM" }))
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap())
}
async fn read(base: &str, p: &str) -> Value {
    reqwest::get(format!("{base}{p}"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}
const ID: &str = "0b8f6f0e-6c0b-4c5e-9d3c-3a4f5b6c7d8e";
const BODY: &str = r#"{"event_type":"transaction.completed","transaction_ref":"OPX-0b8f6f0e6c0b4c5e9d3c3a4f5b6c7d8e","new_status":"completed","amount":999999}"#;
const SANDBOX: &str = r#"{"event":"payment.success","data":{"external_reference":"OPX-0b8f6f0e6c0b4c5e9d3c3a4f5b6c7d8e"}}"#;

#[tokio::test]
async fn don_complet_avec_recu_signe() {
    let (b, f, vk) = setup().await;
    let (c, v) = give(&b, ID, 5000).await;
    assert_eq!(
        (
            c,
            v["lien"]
                .as_str()
                .unwrap()
                .starts_with("https://pay.geniuspay.ci/")
        ),
        (201, true)
    );
    f.lock().unwrap().status = "completed".into();
    let t = now();
    assert_eq!(notify(&b, BODY, &sign(t, BODY), t).await.1["etat"], "recu");
    let s = read(&b, &format!("/v1/dons/{ID}")).await;
    let r: Receipt = serde_json::from_value(s["recu"]["recu"].clone()).unwrap();
    let sig: [u8; 64] = hex::decode(s["recu"]["signature"].as_str().unwrap())
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!((r.amount, r.currency.as_str()), (5000, "XAF"));
    r.verify(&sig, &vk).unwrap();
    assert!(Receipt { amount: 50000, ..r }.verify(&sig, &vk).is_err());
    assert_eq!(read(&b, "/v1/transparence").await["total"], 5000);
}
#[tokio::test]
async fn double_clic_un_seul_paiement() {
    let (b, f, _) = setup().await;
    give(&b, ID, 1000).await;
    assert_eq!(give(&b, ID, 1000).await.0, 201);
    assert_eq!(give(&b, ID, 2000).await.0, 409);
    // Deux appels, mais la même clé d'idempotence : GeniusPay ne crée qu'un paiement.
    assert_eq!(f.lock().unwrap().calls, 2);
}
#[tokio::test]
async fn faux_avis_refuse() {
    let (b, f, _) = setup().await;
    give(&b, ID, 1000).await;
    f.lock().unwrap().status = "completed".into();
    let t = now();
    assert_eq!(
        notify(&b, BODY, &format!("t={t},v1={}", "00".repeat(32)), t)
            .await
            .0,
        401
    );
    assert_eq!(notify(&b, BODY, &sign(t - 301, BODY), t - 301).await.0, 401);
    assert_eq!(read(&b, "/v1/transparence").await["dons_recus"], 0);
}
#[tokio::test]
async fn avis_signe_mais_paiement_non_confirme() {
    let (b, _, _) = setup().await;
    give(&b, ID, 1000).await;
    let t = now();
    assert_eq!(
        notify(&b, BODY, &sign(t, BODY), t).await.1["etat"],
        "en_cours"
    );
}
#[tokio::test]
async fn avis_repete_et_retour_en_arriere() {
    let (b, f, _) = setup().await;
    give(&b, ID, 1000).await;
    f.lock().unwrap().status = "completed".into();
    let t = now();
    let s = sign(t, BODY);
    notify(&b, BODY, &s, t).await;
    assert_eq!(notify(&b, BODY, &s, t).await.1["etat"], "deja_recu");
    f.lock().unwrap().status = "failed".into();
    let s2 = sign(t - 1, BODY);
    assert_eq!(notify(&b, BODY, &s2, t - 1).await.1["etat"], "recu");
    assert_eq!(read(&b, "/v1/transparence").await["dons_recus"], 1);
}
#[tokio::test]
async fn montant_modifie_a_verifier() {
    let (b, f, _) = setup().await;
    give(&b, ID, 1000).await;
    {
        let mut f = f.lock().unwrap();
        f.status = "completed".into();
        f.amount = 100;
    }
    let t = now();
    assert_eq!(
        notify(&b, BODY, &sign(t, BODY), t).await.1["etat"],
        "a_verifier"
    );
}
#[tokio::test]
async fn lien_de_paiement_etranger_refuse() {
    let (b, f, _) = setup().await;
    f.lock().unwrap().link = "https://geniuspay.ci.pirate.example/x".into();
    assert_eq!(give(&b, ID, 1000).await.0, 502);
}
#[tokio::test]
async fn montants_hors_limites() {
    let (b, _, _) = setup().await;
    assert_eq!(give(&b, ID, 199).await.0, 422);
    assert_eq!(give(&b, ID, 500_001).await.0, 422);
}
#[tokio::test]
async fn avis_au_format_sandbox() {
    let (b, f, _) = setup().await;
    give(&b, ID, 1000).await;
    f.lock().unwrap().status = "completed".into();
    let t = now();
    assert_eq!(
        notify(&b, SANDBOX, &sign(t, SANDBOX), t).await.1["etat"],
        "recu"
    );
}
#[test]
fn vecteur_de_test_du_guide() {
    let body = br#"{"event_type":"transaction.completed","transaction_ref":"CMD-1","new_status":"completed","amount":5000,"currency":"XOF"}"#;
    let header = "t=1764943200,v1=b95bdc61fef3f3f415ae15674f452968613af5f794b51baa556c84bd7ba7ba7e";
    let check = |secret, body: &[u8], now| check_signature(secret, header, "1764943200", body, now);
    assert!(check("whsec_test_secret", body, 1764943200));
    assert!(!check("autre", body, 1764943200));
    assert!(!check("whsec_test_secret", &body[1..], 1764943200));
    assert!(!check("whsec_test_secret", body, 1764943200 + 301));
    assert!(!check("", body, 1764943200));
}

/// Le client de l'application contre le service : lien, puis reçu signé vérifié.
#[tokio::test]
async fn application_et_service_de_bout_en_bout() {
    use opportunex_core::donation::{Gift, Service, State as Etat};
    let (base, f, vk) = setup().await;
    let env = |key: [u8; 32]| {
        std::collections::HashMap::from([
            ("OPX_DONS_URL".to_string(), base.clone()),
            ("OPX_DONS_CLE_PUBLIQUE".to_string(), hex::encode(key)),
        ])
    };
    assert!(Service::from_env(&Default::default()).is_none());
    let service = Service::from_env(&env(vk.to_bytes())).unwrap();
    let other = ed25519_dalek::SigningKey::from_bytes(&[9; 32]).verifying_key();
    let liar = Service::from_env(&env(other.to_bytes())).unwrap();
    let gift = |amount| Gift {
        id: ID.into(),
        amount,
        country: "CM".into(),
        state: Etat::APayer,
        created_at: 0,
        receipt: None,
    };
    tokio::task::spawn_blocking(move || {
        let link = service.start(ID, 3000, "CM").unwrap().unwrap();
        assert!(link.starts_with("https://pay.geniuspay.ci/"));
        assert_eq!(service.check(&gift(3000)).unwrap().0, Etat::EnCours);
        f.lock().unwrap().status = "completed".into();
        let (state, receipt) = service.check(&gift(3000)).unwrap();
        assert!(state == Etat::Recu && receipt.is_some());
        assert!(service.check(&gift(9000)).is_err());
        assert!(liar.check(&gift(3000)).is_err());
    })
    .await
    .unwrap();
}
