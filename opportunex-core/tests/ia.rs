//! Serveur d'essai sur la boucle locale : vérifie la requête et la lecture de la réponse.
//! Aucun vrai fournisseur n'est appelé.
use opportunex_core::ai::{self, AiError, Provider, Task};
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

fn serve(status: &'static str, body: &'static str) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut got = vec![];
        let mut chunk = [0u8; 4096];
        loop {
            let n = stream.read(&mut chunk).unwrap();
            got.extend_from_slice(&chunk[..n]);
            let text = String::from_utf8_lossy(&got).into_owned();
            if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                let length: usize = head
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(str::trim)
                            .map(String::from)
                    })
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                if rest.len() >= length || n == 0 {
                    break;
                }
            }
        }
        write!(stream, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
        String::from_utf8_lossy(&got).into_owned()
    });
    (url, handle)
}

fn claude(url: &str) -> Provider {
    Provider::Claude {
        key: "cle-d-essai".into(),
        model: "claude-opus-5-5".into(),
        url: url.into(),
    }
}

#[test]
fn i01_reglages_et_reponses() {
    let env = ai::parse_env("\u{feff}# commentaire\nANTHROPIC_API_KEY=\"abc\"\nOLLAMA_MODEL=m\nOLLAMA_URL=http://exemple.org:1\nVIDE=\n");
    assert_eq!(env.len(), 3);
    // Une adresse « locale » qui ne l'est pas est ignorée.
    let found = ai::providers(&env);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name(), "Anthropic (claude-opus-5-5)");
    assert!(ai::providers(&ai::parse_env("")).is_empty());
    assert_eq!(
        ai::assist(&[], Task::Letter, "fr", "x").unwrap_err(),
        AiError::NotConfigured
    );
    assert_eq!(
        ai::assist(&[], Task::Letter, "fr", "  ").unwrap_err(),
        AiError::Input
    );

    let (url, seen) = serve(
        "200 OK",
        r#"{"stop_reason":"end_turn","content":[{"type":"thinking","thinking":""},{"type":"text","text":"Lettre revue"}]}"#,
    );
    let (reply, by) = ai::assist(&[claude(&url)], Task::Letter, "fr", "Ma lettre").unwrap();
    assert_eq!(
        (reply.as_str(), by.as_str()),
        ("Lettre revue", "Anthropic (claude-opus-5-5)")
    );
    let sent = seen.join().unwrap();
    for part in [
        "x-api-key: cle-d-essai",
        "anthropic-version: 2023-06-01",
        "server-side-fallback-2026-07-01",
        "\"fallbacks\":\"default\"",
        "Ma lettre",
        "never invent",
    ] {
        assert!(sent.contains(part), "{part}");
    }

    let (url, seen) = serve("200 OK", r#"{"stop_reason":"refusal","content":[]}"#);
    assert_eq!(
        ai::assist(&[claude(&url)], Task::Notice, "en", "t").unwrap_err(),
        AiError::Refused
    );
    seen.join().unwrap();

    // Clé refusée : le modèle local prend le relais.
    let (bad, first) = serve("401 Unauthorized", "{}");
    let (good, second) = serve("200 OK", r#"{"message":{"content":"Avis local"}}"#);
    let local = Provider::Ollama {
        url: good,
        model: "m".into(),
    };
    let (reply, by) = ai::assist(&[claude(&bad), local], Task::Answer, "fr", "t").unwrap();
    assert_eq!((reply.as_str(), by.as_str()), ("Avis local", "Ollama (m)"));
    first.join().unwrap();
    assert!(!second.join().unwrap().contains("cle-d-essai"));
}

#[test]
fn i02_gemini_compatible_openai_et_nouvel_essai() {
    let env = ai::parse_env(
        "GEMINI_API_KEY=g\nOPENAI_API_KEY=o\nOPENAI_MODEL=m\nOPENAI_URL=http://exemple.org/v1\n",
    );
    // Une adresse en clair hors de l'appareil est écartée.
    let found = ai::providers(&env);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name(), "Google Gemini (gemini-flash-lite-latest)");
    let bad = ai::parse_env("GEMINI_API_KEY=g\nGEMINI_MODEL=../x?y\n");
    assert!(ai::providers(&bad).is_empty());

    let (url, seen) = serve(
        "200 OK",
        r#"{"candidates":[{"content":{"parts":[{"thought":true,"text":"non"},{"text":"Lettre revue"}]},"finishReason":"STOP"}]}"#,
    );
    let gemini = |url: String| Provider::Gemini {
        key: "cle-g".into(),
        model: "m".into(),
        url,
    };
    let (reply, _) = ai::assist(&[gemini(url)], Task::Letter, "fr", "Ma lettre").unwrap();
    assert_eq!(reply, "Lettre revue");
    let sent = seen.join().unwrap();
    assert!(sent.contains("x-goog-api-key: cle-g") && sent.contains("systemInstruction"));

    let (url, seen) = serve(
        "400 Bad Request",
        r#"{"error":{"status":"API_KEY_INVALID"}}"#,
    );
    assert_eq!(ai::probe(&gemini(url)).unwrap_err(), AiError::Key);
    seen.join().unwrap();

    let (url, seen) = serve(
        "200 OK",
        r#"{"choices":[{"message":{"content":"Avis"},"finish_reason":"stop"}]}"#,
    );
    let other = Provider::OpenAi {
        key: "cle-o".into(),
        model: "m".into(),
        url,
    };
    assert_eq!(
        ai::assist(&[other], Task::Notice, "fr", "t").unwrap().0,
        "Avis"
    );
    assert!(seen.join().unwrap().contains("authorization: Bearer cle-o"));
}

#[test]
fn i03_limites_d_usage() {
    let mut state = String::new();
    for _ in 0..ai::PER_MINUTE {
        state = ai::count(&state, 60, None).unwrap();
    }
    assert_eq!(ai::count(&state, 61, None).unwrap_err(), AiError::Limit);
    // La minute suivante repart, jusqu'à la limite du jour.
    state = ai::count(&state, 120, Some("6")).unwrap();
    assert_eq!(
        ai::count(&state, 180, Some("6")).unwrap_err(),
        AiError::Limit
    );
    assert!(ai::count(&state, 86_400, Some("6")).is_ok());
    assert_eq!(ai::count("", 0, Some("0")).unwrap_err(), AiError::Limit);
}

/// Appel réel, à la demande : `cargo test -p opportunex-core --test ia -- --ignored`.
#[test]
#[ignore = "appelle Google avec la clé d'OPX_GEMINI_KEY"]
fn i99_gemini_reel() {
    let key = std::env::var("OPX_GEMINI_KEY").expect("OPX_GEMINI_KEY absent");
    let env = [("GEMINI_API_KEY".to_string(), key)].into_iter().collect();
    let found = ai::providers(&env);
    let (reply, by) = ai::assist(
        &found,
        Task::Notice,
        "fr",
        "Bourse de master au Cameroun. Dépôt avant le 15 mars 2027. Licence exigée.",
    )
    .unwrap();
    println!("{by} : {} caractères\n{reply}", reply.chars().count());
}
