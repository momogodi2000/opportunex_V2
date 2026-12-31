//! Dons et assistance : un petit serveur local joue le portail. Aucun paiement réel.
use opportunex_core::{
    donation::{self, State},
    portal::*,
    store::Store,
    vault,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
};

const ID: &str = "6f1c2a9e-1111-4222-8333-444455556666";

type Seen = Arc<Mutex<Vec<(String, String)>>>;

fn serve(code: u16, answer: Value) -> (url::Url, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen: Seen = Default::default();
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut first, mut length) = (String::new(), 0);
            reader.read_line(&mut first).unwrap();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                if line.len() <= 2 {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            log.lock()
                .unwrap()
                .push((first.trim().to_string(), String::from_utf8(body).unwrap()));
            let text = answer.to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    (base.parse().unwrap(), seen)
}

const GIFT: Donation = Donation {
    id: ID,
    amount: 1000,
    country: "CM",
    email: "",
    locale: "fr",
};

fn answer(etat: &str) -> Value {
    json!({"id":ID,"app":"opportunex","etat":etat,"montant":1000,"pays":"CM","devise":"XAF","recu":null})
}

#[test]
fn p01_un_don_envoie_le_strict_necessaire_et_verifie_la_page() {
    let mut created = answer("en_cours");
    created["lien"] = json!("https://pay.geniuspay.ci/c/1");
    let (base, seen) = serve(201, created.clone());
    let status = donate(&base, GIFT).unwrap();
    assert_eq!(status.state, State::EnCours);
    assert_eq!(
        status.checkout.as_deref(),
        Some("https://pay.geniuspay.ci/c/1")
    );
    let (line, body) = seen.lock().unwrap()[0].clone();
    assert!(line.starts_with("POST /api/v1/dons "));
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({"id":ID,"app":"opportunex","montant":1000,"pays":"CM","locale":"fr"})
    );

    let (base, seen) = serve(201, created.clone());
    donate(
        &base,
        Donation {
            email: " a@example.org ",
            ..GIFT
        },
    )
    .unwrap();
    assert!(seen.lock().unwrap()[0]
        .1
        .contains(r#""email":"a@example.org""#));

    for bad in [
        "http://pay.geniuspay.ci/c",
        "https://geniuspay.ci.example.org/c",
        "https://u@pay.geniuspay.ci/c",
        "https://ailleurs.example/c",
    ] {
        created["lien"] = json!(bad);
        assert_eq!(
            donate(&serve(201, created.clone()).0, GIFT),
            Err(PortalError::Answer)
        );
    }
}

#[test]
fn p02_le_statut_vient_du_portail_et_les_erreurs_sont_dites() {
    let mut paid = answer("recu");
    paid["recu"] = json!({"recu":{"donation":ID,"amount":1000,"currency":"XAF","paid_at":5,"beneficiary":"ETS"},"signature":"00"});
    let (base, seen) = serve(200, paid);
    let status = donation_status(&base, GIFT).unwrap();
    assert_eq!(
        (status.state, status.receipt.unwrap().paid_at),
        (State::Recu, 5)
    );
    assert!(seen.lock().unwrap()[0]
        .0
        .starts_with(&format!("GET /api/v1/dons/{ID} ")));

    let mut other = answer("recu");
    other["montant"] = json!(5);
    assert_eq!(
        donation_status(&serve(200, other).0, GIFT),
        Err(PortalError::Answer)
    );

    for (code, error) in [
        (422, PortalError::Input),
        (409, PortalError::Conflict),
        (429, PortalError::Busy),
        (503, PortalError::Closed),
        (502, PortalError::Down),
        (302, PortalError::Down),
    ] {
        assert_eq!(donate(&serve(code, json!({})).0, GIFT), Err(error));
    }
    // Rien n'est envoyé pour un montant ou un pays hors limites ; portail éteint : dit.
    let closed: url::Url = "http://127.0.0.1:1".parse().unwrap();
    assert_eq!(
        donate(
            &closed,
            Donation {
                amount: 100,
                ..GIFT
            }
        ),
        Err(PortalError::Input)
    );
    assert_eq!(
        donate(
            &closed,
            Donation {
                country: "US",
                ..GIFT
            }
        ),
        Err(PortalError::Input)
    );
    assert_eq!(donate(&closed, GIFT), Err(PortalError::Down));
}

#[test]
fn p03_un_nouvel_essai_reprend_le_meme_identifiant() {
    let (_, key, _) = vault::create("mot de passe long").unwrap();
    let store = Store::open(":memory:", &key).unwrap();
    let first = donation::prepare(&store, 1000, "CM", "a", 100).unwrap();
    assert_eq!(
        donation::prepare(&store, 1000, "CM", "b", 200).unwrap(),
        first
    );
    assert_eq!(
        donation::prepare(&store, 2000, "CM", "c", 200).unwrap(),
        "c"
    );
    // Trop ancien pour le portail : nouvel identifiant.
    assert_eq!(
        donation::prepare(&store, 1000, "CM", "d", 100 + 23 * 3600).unwrap(),
        "d"
    );
    donation::update(&store, "d", State::Recu, None).unwrap();
    assert_eq!(
        donation::prepare(&store, 1000, "CM", "e", 100 + 23 * 3600).unwrap(),
        "e"
    );
    assert!(donation::prepare(&store, 100, "CM", "f", 1).is_err());
    let e = donation::find(&store, "d").unwrap().unwrap();
    assert_eq!((e.state, e.amount), (State::Recu, 1000));
}

#[test]
fn p04_une_demande_d_assistance_ne_contient_que_la_saisie() {
    let ticket = Ticket {
        id: ID.into(),
        category: "bug".into(),
        email: "a@example.org".into(),
        name: String::new(),
        subject: "Sujet".into(),
        message: "Un message assez long".into(),
        locale: "fr".into(),
        attachments: vec![],
    };
    let body = ticket_body(&ticket, "windows", None).unwrap();
    let mut keys: Vec<_> = body.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        ["app", "category", "email", "id", "locale", "message", "os", "subject", "version"]
    );
    let text = diagnostics("fr");
    assert!(!text.contains('/') && !text.contains('\\') && text.len() < 200);
    assert_eq!(
        ticket_body(&ticket, "windows", Some(&text)).unwrap()["diagnostics"],
        text
    );
    for bad in [
        Ticket {
            category: "autre".into(),
            ..ticket.clone()
        },
        Ticket {
            email: "a@b".into(),
            ..ticket.clone()
        },
        Ticket {
            subject: "ab".into(),
            ..ticket.clone()
        },
        Ticket {
            message: "court".into(),
            ..ticket.clone()
        },
        Ticket {
            name: "n".repeat(81),
            ..ticket.clone()
        },
    ] {
        assert_eq!(ticket_body(&bad, "windows", None), Err(PortalError::Input));
    }
    let (base, seen) = serve(201, json!({"reference":"T-1","status":"open"}));
    assert_eq!(send_ticket(&base, &body).unwrap().reference, "T-1");
    assert!(seen.lock().unwrap()[0]
        .0
        .starts_with("POST /api/v1/support/tickets "));
    let refused = serve(429, json!({"error":"RATE_LIMIT"})).0;
    assert_eq!(send_ticket(&refused, &body), Err(PortalError::Busy));
}

#[test]
fn p05_les_pieces_jointes_sont_limitees_et_verifiees() {
    let file = |name: &str, data: &[u8]| Attachment {
        name: name.into(),
        data: data.to_vec(),
    };
    let with = |attachments: Vec<Attachment>| {
        ticket_body(
            &Ticket {
                id: ID.into(),
                category: "bug".into(),
                email: "a@example.org".into(),
                name: String::new(),
                subject: "Sujet".into(),
                message: "Un message assez long".into(),
                locale: "fr".into(),
                attachments,
            },
            "linux",
            None,
        )
    };
    let body = with(vec![
        file("a.png", b"\x89PNG\r\n\x1a\nx"),
        file("journal.log", b"abc"),
    ])
    .unwrap();
    assert_eq!(
        body["attachments"][1],
        json!({"name":"journal.log","type":"text/plain","data":"YWJj"})
    );
    assert_eq!(body["attachments"][0]["type"], "image/png");
    assert!(with(vec![]).unwrap().get("attachments").is_none());
    for bad in [
        vec![file("a.exe", b"MZ")],
        vec![file("a.png", b"pas une image")],
        vec![file("../a.txt", b"abc")],
        vec![file("a.txt", b"a\0b")],
        vec![file("a.pdf", b"")],
        vec![
            file("a.txt", b"a"),
            file("b.txt", b"b"),
            file("c.txt", b"c"),
        ],
    ] {
        assert_eq!(with(bad), Err(PortalError::Attachment));
    }
    let half = vec![b'a'; MAX_FILES_BYTES / 2 + 1];
    assert_eq!(
        with(vec![file("a.txt", &half), file("b.txt", &half)]),
        Err(PortalError::TooLarge)
    );
    for (code, answer, error) in [
        (400, "invalid_attachment", PortalError::Attachment),
        (400, "too_large", PortalError::TooLarge),
        (400, "invalid_fields", PortalError::Input),
        (413, "", PortalError::TooLarge),
    ] {
        let base = serve(code, json!({ "error": answer })).0;
        assert_eq!(send_ticket(&base, &json!({})), Err(error));
    }
}
