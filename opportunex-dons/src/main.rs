use opportunex_core::ai::parse_env;
use opportunex_dons::{router, App, Config};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Les variables d'environnement priment sur le fichier .env.
    let file = std::env::var("OPX_ENV_FILE").unwrap_or_else(|_| ".env".into());
    let values = parse_env(&std::fs::read_to_string(file).unwrap_or_default());
    let get = |k: &str| {
        std::env::var(k)
            .ok()
            .or_else(|| values.get(k).cloned())
            .filter(|v| !v.is_empty())
    };
    let var = |k: &str| get(k).ok_or_else(|| format!("variable {k} absente"));

    // Service retiré : les nouveaux dons passent par monthenetwork.com. Il ne démarre que
    // sur demande explicite, pour rapprocher l'historique d'un ancien déploiement.
    if get("OPX_SERVICE_HISTORIQUE").as_deref() != Some("oui") {
        return Err("service de dons retiré (voir docs/OFFICIAL_PORTAL.md) ; \
                    OPX_SERVICE_HISTORIQUE=oui pour consulter l'historique"
            .into());
    }

    let seed: [u8; 32] = hex::decode(var("OPX_CLE_RECU")?)?
        .try_into()
        .map_err(|_| "OPX_CLE_RECU doit contenir 32 octets")?;
    let secret_key = var("GENIUSPAY_SECRET_KEY")?;
    let environment = if secret_key.starts_with("sk_live_") {
        "live"
    } else if secret_key.starts_with("sk_sandbox_") {
        "sandbox"
    } else {
        return Err("GENIUSPAY_SECRET_KEY doit commencer par sk_live_ ou sk_sandbox_".into());
    };
    let receipt_key = ed25519_dalek::SigningKey::from_bytes(&seed);
    println!(
        "Clé publique des reçus (OPX_DONS_CLE_PUBLIQUE) : {}",
        hex::encode(receipt_key.verifying_key().to_bytes())
    );
    let cfg = Config {
        gateway: get("GENIUSPAY_API_BASE").unwrap_or("https://api.geniuspay.ci/v2".into()),
        secret_key,
        webhook_secret: var("GENIUSPAY_WEBHOOK_SECRET")?,
        checkout_hosts: get("GENIUSPAY_CHECKOUT_HOSTS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        environment: environment.into(),
        beneficiary: "ETS Monthe Network".into(),
        receipt_key,
    };
    let app = App::new(cfg, rusqlite::Connection::open(var("OPX_DONS_DB")?)?)?;
    let l =
        tokio::net::TcpListener::bind(get("OPX_ECOUTE").unwrap_or("127.0.0.1:8090".into())).await?;
    axum::serve(l, router(app)).await?;
    Ok(())
}
