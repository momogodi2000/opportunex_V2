use ed25519_dalek::{Signer, SigningKey};
use opportunex_core::{
    audit::*,
    connector,
    dedup::*,
    donation::*,
    extract::*,
    net::*,
    query, scam,
    score::*,
    store::Store,
    tracking::{self, change, MoveError, Status},
    vault,
};
use rand::{Rng, SeedableRng};

#[test]
fn t01_requete_de_reference() {
    let f = query::interpret(
        "bourses de master en cybersécurité entièrement financées pour étudiants internationaux",
    );
    assert_eq!(
        (
            f.category.as_deref(),
            f.level.as_deref(),
            f.funding.as_deref(),
            f.audience.as_deref()
        ),
        (
            Some("bourse"),
            Some("master"),
            Some("integral"),
            Some("international")
        )
    );
    assert_eq!(f.keywords, ["cybersecurite"]);
}
#[test]
fn t02_requete_en_anglais() {
    let f = query::interpret("remote job in Cameroon for accountant");
    assert_eq!(
        (f.category.as_deref(), f.remote, f.countries, f.keywords),
        (
            Some("emploi"),
            true,
            vec!["CM".to_string()],
            vec!["accountant".to_string()]
        )
    );
}
#[test]
fn t03_date_publiee_ou_non_precisee() {
    assert_eq!(
        deadline("Date limite : 15 mars 2027.").display(),
        "2027-03-15"
    );
    assert_eq!(deadline("Deadline: March 15, 2027").display(), "2027-03-15");
    assert_eq!(
        deadline("Clôture le 28/02/2027 à 17h").display(),
        "2027-02-28"
    );
    assert_eq!(
        deadline("Publié le 3 janvier 2027. Dossier complet exigé.").display(),
        "Non précisé"
    );
    assert_eq!(
        deadline("Date limite : 31 février 2027").display(),
        "Non précisé"
    );
}
#[test]
fn t04_reponse_ia_sans_preuve_rejetee() {
    let mk = |e: &str| Field {
        value: Some("2027-05-01".into()),
        provenance: Provenance::Explicite,
        evidence: Some(e.into()),
    };
    let src = "Les dossiers sont reçus jusqu'au 1er mai 2027.";
    assert!(verify_ai(mk("jusqu'au 1er mai 2027"), src).value.is_some());
    assert_eq!(
        verify_ai(mk("jusqu'au 9 juin 2027"), src).display(),
        "Non précisé"
    );
    assert_eq!(verify_ai(mk(""), src).display(), "Non précisé");
}
#[test]
fn t05_flux_rss() {
    let x = "<rss><channel><title>Site</title><item><title>Appel &amp; projets</title><link>https://a.cm/1</link><description><![CDATA[<b>Texte</b>]]></description></item><item><title>Sans lien</title></item></channel></rss>";
    let r = rss(x).unwrap();
    assert_eq!(
        (r.len(), r[0].title == "Appel & projets", r[0].link.as_str()),
        (1, true, "https://a.cm/1")
    );
    assert!(rss("<!DOCTYPE a [<!ENTITY x \"y\">]><rss/>").is_err());
}
#[test]
fn t06_doublons() {
    let n = |u: &str, t: &str, o| Notice {
        url: u.into(),
        title: t.into(),
        organisation: "AUF".into(),
        deadline: Some("2027-03-01".into()),
        official: o,
    };
    let v = [
        n(
            "https://agregateur.example/9?utm_source=x",
            "Bourse de master AUF 2027",
            false,
        ),
        n(
            "https://autre.example/z",
            "Bourse de Master AUF 2027 !",
            false,
        ),
        n(
            "https://www.auf.org/b?utm_medium=mail",
            "Bourse de master AUF 2027",
            true,
        ),
        n("https://x.example/2", "Mobilité doctorale", false),
    ];
    let g = group(&v);
    assert_eq!((g.len(), g[0][0], g[0].len()), (2, 2, 3));
    assert_eq!(
        canonical_url("http://www.a.cm/x/?b=2&utm_source=f&a=1#h"),
        canonical_url("https://a.cm/x?a=1&b=2")
    );
}
#[test]
fn t07_adresses_internes_refusees() {
    for u in [
        "http://127.0.0.1/",
        "http://2130706433/",
        "http://0x7f.1/",
        "http://10.0.0.1",
        "http://169.254.169.254/latest/meta-data",
        "http://[::1]/",
        "http://[::ffff:192.168.1.1]/",
        "http://localhost./",
        "http://[64:ff9b::7f00:1]/",
        "http://100.64.0.1",
        "file:///etc/passwd",
        "https://u:p@a.cm/",
    ] {
        assert!(check_url(u).is_err(), "{u}");
    }
    assert!(check_url("https://www.minfopra.gov.cm/").is_ok());
}
#[test]
fn t08_robots() {
    let r = Robots::parse("User-agent: *\nDisallow: /\n\nUser-agent: Opportunex\nDisallow: /prive\nAllow: /prive/offres\nDisallow: /*.pdf$\nCrawl-delay: 5", "Opportunex/3.0");
    assert!(
        r.allowed("/")
            && r.allowed("/prive/offres/1")
            && !r.allowed("/prive/x")
            && !r.allowed("/a/b.pdf")
    );
    assert_eq!(r.delay(), 5.0);
    let d = Robots::parse("User-agent: *\nDisallow: /", "Opportunex/3.0");
    assert!(!d.allowed("/a"));
    assert_eq!(Robots::parse("", "Opportunex").delay(), MIN_DELAY_SECONDS);
}
fn profile() -> Profile {
    Profile {
        skills: vec!["Linux".into(), "Réseaux".into()],
        level: 5,
        years: 2,
        country: "CM".into(),
        languages: vec!["Français".into()],
        goals: vec!["emploi".into()],
    }
}
fn offer() -> Offer {
    Offer {
        skills: vec!["linux".into(), "réseaux".into()],
        level: Some(5),
        years: Some(2),
        countries: vec!["CM".into()],
        languages: vec!["français".into()],
        category: "emploi".into(),
        days_left: Some(20),
        ..Default::default()
    }
}
#[test]
fn t09_score_explique() {
    let m = compare(&profile(), &offer());
    assert_eq!((m.score, m.eligibility), (100, Eligibility::Compatible));
    let m = compare(
        &profile(),
        &Offer {
            skills: vec!["linux".into(), "python".into()],
            ..offer()
        },
    );
    assert_eq!(
        (m.score, m.missing, m.eligibility),
        (85, vec!["python".to_string()], Eligibility::AVerifier)
    );
}
#[test]
fn t10_eligibilite_jamais_devinee() {
    let m = compare(
        &profile(),
        &Offer {
            level: None,
            ..offer()
        },
    );
    assert_eq!(m.eligibility, Eligibility::AVerifier);
    assert!(m.lines[1].percent.is_none());
    assert_eq!(
        compare(
            &profile(),
            &Offer {
                days_left: Some(-1),
                ..offer()
            }
        )
        .score,
        0
    );
    assert_eq!(
        compare(
            &profile(),
            &Offer {
                level: Some(8),
                ..offer()
            }
        )
        .eligibility,
        Eligibility::CritereNonRempli
    );
}
#[test]
fn t11_suivi_de_candidature() {
    assert_eq!(
        change(Status::Prete, Status::Soumise, false),
        Err(MoveError::NeedsUser)
    );
    assert_eq!(
        change(Status::Prete, Status::Soumise, true),
        Ok(Status::Soumise)
    );
    assert_eq!(
        change(Status::Decouverte, Status::Acceptee, true),
        Err(MoveError::Forbidden)
    );
    let n = tracking::ALL
        .iter()
        .flat_map(|a| tracking::ALL.iter().map(move |b| (*a, *b)))
        .filter(|(a, b)| change(*a, *b, true).is_ok())
        .count();
    assert_eq!(n, 22);
}
#[test]
fn t12_coffre() {
    assert!(matches!(
        vault::create("court"),
        Err(vault::VaultError::Weak)
    ));
    let (h, k, phrase) = vault::create("mot de passe long").unwrap();
    assert_eq!(phrase.split(' ').count(), 12);
    assert!(vault::unlock(&h, "mot de passe faux").is_err());
    assert_eq!(
        *vault::unlock(&h, "mot de passe long").unwrap().hex(),
        *k.hex()
    );
    let (h2, k2) = vault::recover(&h, &phrase.to_uppercase(), "nouveau mot de passe").unwrap();
    assert_eq!(*k2.hex(), *k.hex());
    assert!(
        vault::unlock(&h2, "mot de passe long").is_err()
            && vault::unlock(&h2, "nouveau mot de passe").is_ok()
    );
    let mut c = vault::seal(&k, b"cv", b"document:1");
    assert!(vault::open(&k, &c, b"document:2").is_err());
    c[30] ^= 1;
    assert!(vault::open(&k, &c, b"document:1").is_err());
}
#[test]
fn t13_attente_apres_echecs() {
    assert_eq!([4, 5, 6, 30].map(vault::wait_seconds), [0, 30, 60, 3600]);
}
#[test]
fn t14_base_chiffree() {
    let p = std::env::temp_dir().join(format!("opportunex-{}.db", std::process::id()));
    let p = p.to_str().unwrap();
    let _ = std::fs::remove_file(p);
    let (_, k, _) = vault::create("mot de passe long").unwrap();
    {
        let s = Store::open(p, &k).unwrap();
        assert!(s
            .add(
                "https://a.cm/1?utm_source=x",
                "Bourse cybersécurité",
                "MINESUP",
                "SECRETVISIBLE",
                Some("2026-01-01"),
                0
            )
            .unwrap());
        assert!(!s.add("https://a.cm/1", "copie", "x", "y", None, 0).unwrap());
        assert!(s.add("sans adresse", "x", "x", "x", None, 0).is_err());
        assert_eq!(s.search("cybersecurite", 5).unwrap().len(), 1);
        assert_eq!(s.search("\" OR 1=1 --", 5).unwrap().len(), 0);
        assert_eq!(s.expire("2026-12-29").unwrap(), 1);
    }
    let raw = std::fs::read(p).unwrap();
    assert!(
        !raw.starts_with(b"SQLite format 3") && !raw.windows(13).any(|w| w == b"SECRETVISIBLE")
    );
    let (_, other, _) = vault::create("mot de passe long").unwrap();
    assert!(Store::open(p, &other).is_err());
    for e in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{p}{e}"));
    }
}
#[test]
fn t15_journal_inviolable() {
    let mut j = Journal::default();
    for i in 0..5 {
        j.add(
            i,
            "envoi_ia",
            "profil de paul@exemple.cm au 699123456 clé sk_live_abc",
        );
    }
    assert!(
        !j.entries[0].detail.contains("paul")
            && !j.entries[0].detail.contains("699")
            && !j.entries[0].detail.contains("abc")
    );
    let anchor = j.head();
    assert_eq!(j.verify(Some(&anchor)), Ok(()));
    let mut a = j.clone();
    a.entries[2].detail = "rien".into();
    assert_eq!(a.verify(None), Err(3));
    let mut b = j.clone();
    b.entries.remove(1);
    assert!(b.verify(None).is_err());
    let mut c = j.clone();
    c.entries.pop();
    assert!(c.verify(None).is_ok() && c.verify(Some(&anchor)).is_err());
}
#[test]
fn t16_connecteur_signe() {
    let k = SigningKey::from_bytes(&[3; 32]);
    let j = br#"{"id":"auf","version":2,"name":"AUF","feed":"https://www.auf.org/feed","country":"FR","min_delay":2}"#;
    let s = k.sign(j).to_bytes();
    let keys = [k.verifying_key()];
    assert_eq!(connector::load(j, &s, &keys, Some(1)).unwrap().id, "auf");
    assert_eq!(
        connector::load(j, &s, &keys, Some(3)),
        Err(connector::ConnectorError::Downgrade)
    );
    let mut bad = j.to_vec();
    bad[8] = b'X';
    assert_eq!(
        connector::load(&bad, &s, &keys, None),
        Err(connector::ConnectorError::Signature)
    );
    assert!(connector::load(
        j,
        &s,
        &[SigningKey::from_bytes(&[4; 32]).verifying_key()],
        None
    )
    .is_err());
    let e = br#"{"id":"x","version":1,"name":"x","feed":"http://127.0.0.1/","country":"CM","min_delay":2,"script":"rm"}"#;
    assert_eq!(
        connector::load(e, &k.sign(e).to_bytes(), &keys, None),
        Err(connector::ConnectorError::Format)
    );
}
#[test]
fn t17_don_hors_ligne() {
    assert!(Intent::new("a", 199, true).is_err() && Intent::new("a", 500_001, true).is_err());
    let mut d = Intent::new("a", 1000, false).unwrap();
    assert_eq!(d.state, State::EnAttenteReseau);
    assert!(d.network_back());
    assert_eq!(d.state, State::APayer);
    assert!(!d.network_back());
}
const DOM: &[&str] = &["campusfrance.org", "minfopra.gov.cm"];
fn risk(t: &str, u: Option<&str>) -> scam::Report {
    scam::analyse(&scam::Context {
        text: t,
        url: u,
        official_domains: DOM,
    })
}
#[test]
fn t18_arnaques() {
    let r = risk("Vous avez été retenu ! Envoyez 15 000 FCFA de frais de dossier par Orange Money dans les 24h", None);
    assert_eq!((r.level, r.score), (scam::Level::RisqueEleve, 100));
    assert_eq!(
        risk("Bourse", Some("https://campusfrance-bourses.com/")).level,
        scam::Level::RisqueEleve
    );
    assert_eq!(
        risk("Bourse", Some("https://www.campusfrance.org/fr")).score,
        0
    );
    assert_eq!(
        risk(
            "Le dossier est gratuit. Aucun frais de dossier n'est demandé.",
            None
        )
        .score,
        0
    );
    assert_eq!(
        risk("Donnez votre code PIN pour confirmer", None).level,
        scam::Level::RisqueEleve
    );
}
#[test]
fn t19_entrees_aleatoires_sans_plantage() {
    let mut g = rand::rngs::StdRng::seed_from_u64(1);
    let pool: Vec<char> = "abé0129/.:-?&=#%[]<>!\"' \n\u{202f}日date limite mars 2027 http://"
        .chars()
        .collect();
    for _ in 0..20_000 {
        let s: String = (0..g.gen_range(0..60))
            .map(|_| pool[g.gen_range(0..pool.len())])
            .collect();
        let _ = (
            check_url(&s),
            deadline(&s),
            rss(&s),
            canonical_url(&s),
            query::interpret(&s),
            risk(&s, Some(&s)),
            Robots::parse(&s, "Opportunex").allowed(&s),
            redact(&s),
        );
    }
}
/// 40 textes écrits pour l'exercice : ce n'est PAS une mesure sur de vraies annonces.
#[test]
fn t20_corpus_synthetique() {
    let c = include_str!("corpus.txt");
    let (mut tp, mut fp, mut tn, mut fnn) = (0, 0, 0, 0);
    for l in c.lines().filter(|l| !l.is_empty()) {
        let (k, t) = l.split_once('|').unwrap();
        match (k, risk(t, None).level != scam::Level::AucunSignal) {
            ("A", true) => tp += 1,
            ("A", false) => {
                fnn += 1;
                println!("manqué : {t}")
            }
            (_, true) => {
                fp += 1;
                println!("fausse alerte : {t}")
            }
            _ => tn += 1,
        }
    }
    println!("vrais positifs {tp}, faux positifs {fp}, vrais négatifs {tn}, faux négatifs {fnn}");
    assert_eq!(tp + fp + tn + fnn, 40);
    assert!(tp >= 14 && fp <= 4);
}
