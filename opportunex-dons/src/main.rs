use opportunex_dons::{router, App, Config};
fn var(k: &str) -> String {
    std::env::var(k)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| panic!("variable {k} absente"))
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seed: [u8; 32] = hex::decode(var("OPX_CLE_RECU"))?
        .try_into()
        .map_err(|_| "OPX_CLE_RECU doit contenir 32 octets")?;
    let key = var("GENIUSPAY_PUBLIC_KEY");
    let environment = if key.starts_with("pk_live_") {
        "live"
    } else {
        "sandbox"
    }
    .to_string();
    let cfg = Config {
        gateway: "https://geniuspay.ci/api/v1/merchant".into(),
        public_key: key,
        webhook_secret: var("GENIUSPAY_WEBHOOK_SECRET"),
        checkout_hosts: var("GENIUSPAY_CHECKOUT_HOSTS")
            .split(',')
            .map(|s| s.trim().to_string())
            .collect(),
        environment,
        beneficiary: "ETS Monthe Network".into(),
        receipt_key: ed25519_dalek::SigningKey::from_bytes(&seed),
    };
    let app = App::new(cfg, rusqlite::Connection::open(var("OPX_DONS_DB"))?)?;
    let l = tokio::net::TcpListener::bind(
        std::env::var("OPX_ECOUTE").unwrap_or("127.0.0.1:8090".into()),
    )
    .await?;
    axum::serve(l, router(app)).await?;
    Ok(())
}
