//! Mises à jour : signature, refus des retours en arrière, reprise et empreinte.
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signer, SigningKey};
use opportunex_core::update::{
    download, evaluate, newer, pick, public_key, verified, Asset, Query, Trust, UpdateError,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
};

const QUERY: Query = Query {
    platform: "windows-x64",
    current: "4.0.0-dev.1",
    channel: "preview",
};

fn signer() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn manifest(version: &str) -> Value {
    json!({"app":"opportunex","platform":"windows-x64","channel":"preview","version":version,
        "published_at":"2027-01-01T00:00:00Z","mandatory":false,"min_supported":null,
        "assets":[{"name":"Opportunex_setup.exe","url":"/releases/o.exe","size":3,
        "sha256":"a".repeat(64)}]})
}

fn answer(manifest: &Value, key: Option<&SigningKey>) -> Value {
    let text = manifest.to_string();
    let signature = key.map(|k| STANDARD.encode(k.sign(text.as_bytes()).to_bytes()));
    json!({"app":"opportunex","platform":"windows-x64","channel":"preview","available":true,
        "update_available":true,"check_after_seconds":21600,
        "release":{"version":manifest["version"],"notes":"Nouveautés"},
        "manifest":key.map(|_| text),"signature":signature})
}

fn judge(v: &Value) -> Result<opportunex_core::update::Check, UpdateError> {
    evaluate(&v.to_string(), QUERY, Some(&signer().verifying_key()))
}

#[test]
fn les_versions_suivent_semver() {
    for (a, b) in [
        ("4.0.0-dev.1", "4.0.0-dev"),
        ("4.0.0-dev.10", "4.0.0-dev.9"),
        ("4.0.0", "4.0.0-dev.1"),
        ("4.0.1", "4.0.0"),
        ("10.0.0", "9.9.9"),
        ("4.0.0-rc.1", "4.0.0-dev.3"),
    ] {
        assert!(newer(a, b), "{a} > {b}");
        assert!(!newer(b, a), "{b} < {a}");
    }
    for bad in ["4.0", "v4.0.1", "4.0.1.2", "", "4.0.x", "4.0.0-"] {
        assert!(!newer(bad, "1.0.0"), "{bad}");
    }
    assert!(!newer("4.0.0", "4.0.0"));
}

#[test]
fn un_manifeste_signe_permet_le_telechargement() {
    let update = judge(&answer(&manifest("4.0.0-dev.2"), Some(&signer())))
        .unwrap()
        .update
        .unwrap();
    assert_eq!(update.trust, Trust::Signed);
    assert_eq!(update.version, "4.0.0-dev.2");
    assert!(pick(&update.assets, ".exe").is_some());
    assert!(pick(&update.assets, ".deb").is_none());
}

#[test]
fn sans_signature_valide_rien_n_est_telechargeable() {
    let other = SigningKey::from_bytes(&[9; 32]);
    let forged = judge(&answer(&manifest("4.0.0-dev.2"), Some(&other))).unwrap();
    let forged = forged.update.unwrap();
    assert_eq!((forged.trust, forged.assets.len()), (Trust::Invalid, 0));

    let unsigned = judge(&answer(&manifest("4.0.0-dev.2"), None)).unwrap();
    assert_eq!(unsigned.update.unwrap().trust, Trust::Unsigned);

    // Sans clé à la compilation, même un manifeste signé n'est qu'un avis.
    let body = answer(&manifest("4.0.0-dev.2"), Some(&signer())).to_string();
    let update = evaluate(&body, QUERY, None).unwrap().update.unwrap();
    assert_eq!((update.trust, update.assets.len()), (Trust::Unsigned, 0));
}

#[test]
fn seul_le_manifeste_signe_fait_foi() {
    // La partie non signée annonce une version plus récente que le manifeste signé.
    let mut v = answer(&manifest("4.0.0-dev"), Some(&signer()));
    v["release"]["version"] = json!("9.0.0");
    assert!(judge(&v).unwrap().update.is_none(), "retour en arrière");
}

#[test]
fn autre_application_plateforme_ou_canal_refuses() {
    for (field, value) in [
        ("app", "montherecovery"),
        ("platform", "linux-x64"),
        ("channel", "stable"),
    ] {
        let mut m = manifest("4.0.0-dev.2");
        m[field] = json!(value);
        assert_eq!(
            judge(&answer(&m, Some(&signer()))),
            Err(UpdateError::Invalid),
            "{field}"
        );
    }
    let mut m = manifest("4.0.0-dev.2");
    m["assets"][0]["url"] = json!("//ailleurs.example/x.exe");
    assert!(judge(&answer(&m, Some(&signer()))).is_err());
    m["assets"][0]["url"] = json!("/x.exe");
    m["assets"][0]["name"] = json!("..\\x.exe");
    assert!(judge(&answer(&m, Some(&signer()))).is_err());
}

#[test]
fn le_canal_stable_ignore_les_preversions() {
    let mut m = manifest("5.0.0-beta");
    m["channel"] = json!("stable");
    let mut v = answer(&m, Some(&signer()));
    v["channel"] = json!("stable");
    let query = Query {
        channel: "stable",
        ..QUERY
    };
    let check = evaluate(&v.to_string(), query, Some(&signer().verifying_key())).unwrap();
    assert!(check.update.is_none());
}

#[test]
fn une_version_minimale_rend_la_mise_a_jour_obligatoire() {
    let mut m = manifest("4.1.0");
    m["min_supported"] = json!("4.0.0");
    let update = judge(&answer(&m, Some(&signer()))).unwrap().update;
    assert!(update.unwrap().mandatory);
}

#[test]
fn la_cle_publique_est_lue_en_base64() {
    let text = STANDARD.encode(signer().verifying_key().to_bytes());
    assert!(public_key(Some(&text)).is_some());
    assert!(public_key(Some("")).is_none());
    assert!(public_key(Some("pas une clé")).is_none());
    assert!(public_key(None).is_none());
}

/// Petit serveur local : comprend `Range`, peut couper la première réponse.
fn serve(body: Vec<u8>, cut: usize) -> (url::Url, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let ranges = Arc::new(Mutex::new(vec![]));
    let seen = ranges.clone();
    std::thread::spawn(move || {
        let mut first = true;
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut from = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(range) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                    from = range.trim().trim_end_matches('-').parse().unwrap();
                    seen.lock().unwrap().push(range.trim().to_string());
                }
                if line.len() <= 2 {
                    break;
                }
            }
            let rest = &body[from..];
            let status = if from > 0 {
                format!(
                    "206 Partial Content\r\nContent-Range: bytes {from}-{}/{}",
                    body.len() - 1,
                    body.len()
                )
            } else {
                "200 OK".into()
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                rest.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            let sent = if first && cut > 0 { cut } else { rest.len() };
            first = false;
            let _ = stream.write_all(&rest[..sent]);
        }
    });
    (url::Url::parse(&base).unwrap(), ranges)
}

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("opx-maj-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn asset(body: &[u8]) -> Asset {
    Asset {
        name: "paquet.exe".into(),
        url: "/paquet.exe".into(),
        size: body.len() as u64,
        sha256: hex::encode(Sha256::digest(body)),
    }
}

#[test]
fn un_telechargement_coupe_reprend_puis_est_verifie() {
    let body: Vec<u8> = (0..200_000u32).map(|n| n as u8).collect();
    let (base, ranges) = serve(body.clone(), 70_000);
    let folder = folder("reprise");
    let wanted = asset(&body);
    assert_eq!(
        download(&base, &wanted, &folder, &|_| {}),
        Err(UpdateError::Interrupted)
    );
    let file = download(&base, &wanted, &folder, &|_| {}).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), body);
    assert!(verified(&file, &wanted));
    assert_eq!(ranges.lock().unwrap().as_slice(), ["70000-"]);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn une_empreinte_differente_supprime_le_fichier() {
    let body = b"contenu remplace".to_vec();
    let (base, _) = serve(body.clone(), 0);
    let folder = folder("empreinte");
    let mut wanted = asset(&body);
    wanted.sha256 = "0".repeat(64);
    assert_eq!(
        download(&base, &wanted, &folder, &|_| {}),
        Err(UpdateError::Mismatch)
    );
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn la_route_de_telechargement_redirige_vers_un_autre_hote() {
    let body: Vec<u8> = (0..50_000u32).map(|n| n as u8).collect();
    let (storage, _) = serve(body.clone(), 0);
    // Le « portail » répond 302 vers le stockage, comme /api/v1/download.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = url::Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let asked = Arc::new(Mutex::new(String::new()));
    let seen = asked.clone();
    let target = storage.join("/objet?signature=abc").unwrap();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        *seen.lock().unwrap() = line.clone();
        while line.len() > 2 {
            line.clear();
            reader.read_line(&mut line).unwrap();
        }
        let reply = format!(
            "HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(reply.as_bytes()).unwrap();
    });
    let mut wanted = asset(&body);
    wanted.url =
        "/api/v1/download?app=opportunex&version=4.1.0&platform=windows-x64&file=paquet.exe".into();
    let folder = folder("redirection");
    let file = download(&base, &wanted, &folder, &|_| {}).unwrap();
    assert_eq!(std::fs::read(file).unwrap(), body);
    assert!(asked.lock().unwrap().contains(&wanted.url));
    let _ = std::fs::remove_dir_all(folder);
}
