use axum::{
    extract::{Path, State},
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
    don: String,
    link: String,
}
type F = Arc<Mutex<Fake>>;
async fn serve(r: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, r).await.unwrap() });
    format!("http://{a}")
}
/// Faux GeniusPay qui suit la forme décrite dans la documentation publique.
async fn setup() -> (String, F, ed25519_dalek::VerifyingKey) {
    let f: F = Arc::new(Mutex::new(Fake {
        status: "pending".into(),
        link: "https://geniuspay.ci/checkout/MTX-TEST000001".into(),
        ..Default::default()
    }));
    let gw = Router::new()
        .route("/payments", post(|State(f): State<F>, Json(b): Json<Value>| async move {
            let mut f = f.lock().unwrap();
            f.calls += 1; f.amount = b["amount"].as_u64().unwrap() as u32; f.don = b["metadata"]["don_id"].as_str().unwrap().into();
            Json(json!({ "success": true, "data": { "reference": "MTX-TEST000001", "checkout_url": f.link, "status": "pending" } }))
        }))
        .route("/payments/{r}", get(|State(f): State<F>, Path(r): Path<String>| async move {
            let f = f.lock().unwrap();
            Json(json!({ "data": { "reference": r, "amount": f.amount, "status": f.status, "environment": "sandbox", "metadata": { "don_id": f.don } } }))
        })).with_state(f.clone());
    let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
    let vk = key.verifying_key();
    let cfg = Config {
        gateway: serve(gw).await,
        public_key: "pk_sandbox_x".into(),
        webhook_secret: SECRET.into(),
        checkout_hosts: vec!["geniuspay.ci".into()],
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
    hex::encode(m.finalize().into_bytes())
}
async fn notify(base: &str, body: &str, sig: &str, ts: i64) -> (u16, Value) {
    let r = reqwest::Client::new()
        .post(format!("{base}/v1/avis/geniuspay"))
        .header("x-webhook-signature", sig)
        .header("x-webhook-timestamp", ts)
        .body(body.to_string())
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap())
}
async fn give(base: &str, id: &str, m: u32) -> (u16, Value) {
    let r = reqwest::Client::new()
        .post(format!("{base}/v1/dons"))
        .json(&json!({ "id": id, "montant": m }))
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
const BODY: &str =
    r#"{"event":"payment.success","data":{"reference":"MTX-TEST000001","amount":999999}}"#;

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
                .starts_with("https://geniuspay.ci/")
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
    assert_eq!(r.amount, 5000);
    r.verify(&sig, &vk).unwrap();
    assert!(Receipt { amount: 50000, ..r }.verify(&sig, &vk).is_err());
    assert_eq!(read(&b, "/v1/transparence").await["total"], 5000);
}
#[tokio::test]
async fn double_clic_un_seul_paiement() {
    let (b, f, _) = setup().await;
    give(&b, ID, 1000).await;
    assert_eq!(give(&b, ID, 1000).await.0, 200);
    assert_eq!(give(&b, ID, 2000).await.0, 409);
    assert_eq!(f.lock().unwrap().calls, 1);
}
#[tokio::test]
async fn faux_avis_refuse() {
    let (b, f, _) = setup().await;
    give(&b, ID, 1000).await;
    f.lock().unwrap().status = "completed".into();
    let t = now();
    assert_eq!(notify(&b, BODY, &"00".repeat(32), t).await.0, 401);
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
#[test]
fn signature_sans_secret_refusee() {
    let min = i64::MIN.to_string();
    assert!(!check_signature("x", &min, b"x", "00", now()));
    assert!(!check_signature("", "0", b"x", "00", 0));
}
