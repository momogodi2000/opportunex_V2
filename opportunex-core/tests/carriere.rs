use opportunex_core::{
    auto::*, career::*, cv::*, data::Data, rank::*, scam::Level, score::Eligibility,
};
fn d() -> Data {
    Data::load().unwrap()
}
fn cv() -> Cv {
    serde_json::from_str(include_str!("../../exemples/profil_fictif.json")).unwrap()
}
#[test]
fn c01_jeux_de_donnees() {
    let d = d();
    assert_eq!(
        (
            d.jobs.len(),
            d.skill_count(),
            d.jobs.iter().map(|j| j.projects.len()).sum::<usize>(),
            d.sources.len()
        ),
        (48, 134, 96, 111)
    );
    let mut ids: Vec<_> = d
        .sources
        .iter()
        .map(|s| &s.id)
        .chain(d.jobs.iter().map(|j| &j.id))
        .collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    assert!(d
        .sources
        .iter()
        .all(|s| ["consulté", "repéré", "à vérifier"].contains(&s.state.as_str())));
}
#[test]
fn c02_competences_et_synonymes() {
    let s = d().skills_in("Nous cherchons un profil Excel, Power BI et machine learning. Rust apprécié, pas de rusticité.");
    assert_eq!(
        s,
        [
            "Tableur",
            "Visualisation de données",
            "Apprentissage automatique",
            "Rust"
        ]
    );
    assert!(d().skills_in("aucun mot utile ici").is_empty());
}
#[test]
fn c03_classement() {
    let t: Vec<String> = [
        "stage en cybersécurité à Yaoundé",
        "vente de matériel à Yaoundé",
        "stage de cuisine",
        "emploi cybersécurité réseaux cybersécurité",
    ]
    .map(String::from)
    .to_vec();
    let s = bm25("stage cybersécurité", &t);
    assert!(s[0] > s[2] && s[0] > s[3] && s[1] == 0.0);
    assert_eq!(fuse(&[s, vec![90.0, 95.0, 20.0, 60.0]])[0], 0);
    assert!(bm25("x", &[]).is_empty() && fuse(&[]).is_empty());
}
#[test]
fn c04_apprentissage_borne() {
    let base = [30.0, 20.0];
    let mut w = base;
    for _ in 0..500 {
        learn(&mut w, &base, &[1.0, 0.0], true)
    }
    assert_eq!(w, [60.0, 10.0]);
}
#[test]
fn c05_orientation() {
    let d = d();
    let p = orient(
        &d,
        &Beginner {
            skills: vec![
                "réseaux".into(),
                "Linux".into(),
                "Analyse de journaux".into(),
            ],
            interests: vec!["Sécurité".into()],
        },
        3,
    );
    assert_eq!(p[0].job, "analyste-soc");
    assert!(p[0].missing.contains(&"Gestion des risques".to_string()));
    assert!(orient(&d, &Beginner::default(), 3).is_empty());
}
/// Contrôle de cohérence sur nos propres fiches ; ce n'est pas une mesure sur de vraies personnes.
#[test]
fn c06_coherence_orientation() {
    let d = d();
    let (mut one, mut three, mut n) = (0, 0, 0);
    for j in &d.jobs {
        for k in 0..j.skills.len() {
            let skills: Vec<String> = (0..3)
                .map(|i| j.skills[(k + i) % j.skills.len()].clone())
                .collect();
            let p = orient(
                &d,
                &Beginner {
                    skills,
                    interests: vec![],
                },
                3,
            );
            n += 1;
            one += (p[0].job == j.id) as u32;
            three += p.iter().any(|x| x.job == j.id) as u32;
        }
    }
    println!("profils {n}, premier {one}, trois premiers {three}");
    assert!(three as f64 / n as f64 > 0.9);
}
#[test]
fn c07_projets_couvrent_les_manques() {
    for j in &d().jobs {
        let p = projects(j, &j.skills);
        assert!(
            j.skills
                .iter()
                .all(|s| p.iter().any(|x| x.skills.contains(s))),
            "{}",
            j.id
        );
        assert!(projects(j, &[]).is_empty());
    }
    let d = d();
    let j = d.jobs.iter().find(|j| j.id == "data-analyst").unwrap();
    let s = plan(j, &j.skills, 10);
    assert_eq!((s[0].week, s.last().unwrap().week), (1, 5));
}
#[test]
fn c08_cv_debutant() {
    let c = cv();
    let t = c.text();
    assert!(c.check().is_empty(), "{:?}", c.check());
    assert!(
        t.find("Projets").unwrap() < t.find("Formation").unwrap()
            && !t.contains("Expérience professionnelle")
    );
    let mut b = c.clone();
    b.skills.clear();
    b.projects[0].from = "sept 26".into();
    b.summary = "Religion : ★".into();
    assert_eq!(b.check().len(), 4);
}
#[test]
fn c09_cv_sans_invention() {
    let c = cv();
    let before = c.text();
    let k = c.coverage(&d(), "Stage : Excel, SQL, Python et Docker");
    assert_eq!(
        (k.percent, k.missing),
        (Some(50), vec!["Python".to_string(), "Docker".to_string()])
    );
    assert_eq!(c.text(), before);
    assert_eq!(c.coverage(&d(), "Bonjour").percent, None);
}
#[test]
fn c10_word_lisible() {
    let mut c = cv();
    c.name = "A & B <x>".into();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(c.docx().unwrap())).unwrap();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(), &mut s).unwrap();
    assert!(
        s.contains("A &amp; B &lt;x&gt;") && !s.contains("<w:tbl>") && !s.contains("<w:drawing")
    );
}
fn case() -> Case {
    Case {
        score: 90,
        eligibility: Eligibility::Compatible,
        risk: Level::AucunSignal,
        category: "stage".into(),
        official_email: true,
        reviewed: true,
        already_sent: false,
        days_left: Some(5),
    }
}
fn auto() -> Mandate {
    Mandate {
        mode: Mode::Autonome,
        categories: vec!["stage".into()],
        expires_day: 100,
        ..Default::default()
    }
}
#[test]
fn c11_modes() {
    assert_eq!(decide(&Mandate::default(), &case(), 0, 1), Action::Preparer);
    assert_eq!(
        decide(
            &Mandate {
                mode: Mode::Assiste,
                ..auto()
            },
            &case(),
            0,
            1
        ),
        Action::OuvrirPage
    );
    assert_eq!(decide(&auto(), &case(), 0, 1), Action::Envoyer);
}
#[test]
fn c12_garde_fous() {
    let e = |f: &dyn Fn(&mut Mandate, &mut Case)| {
        let (mut m, mut c) = (auto(), case());
        f(&mut m, &mut c);
        decide(&m, &c, 0, 1)
    };
    for f in [
        &|_: &mut Mandate, c: &mut Case| c.score = 79,
        &|_: &mut Mandate, c: &mut Case| c.reviewed = false,
        &|_: &mut Mandate, c: &mut Case| c.risk = Level::Prudence,
        &|_: &mut Mandate, c: &mut Case| c.eligibility = Eligibility::AVerifier,
        &|_: &mut Mandate, c: &mut Case| c.official_email = false,
        &|_: &mut Mandate, c: &mut Case| c.category = "emploi".into(),
        &|_: &mut Mandate, c: &mut Case| c.days_left = None,
        &|m: &mut Mandate, _: &mut Case| m.expires_day = 0,
        &|m: &mut Mandate, _: &mut Case| m.paused = true,
        &|_: &mut Mandate, c: &mut Case| c.already_sent = true,
        &|m: &mut Mandate, c: &mut Case| {
            m.min_score = 0;
            c.score = 69
        },
        &|_: &mut Mandate, c: &mut Case| c.risk = Level::RisqueEleve,
    ] as [&dyn Fn(&mut Mandate, &mut Case); 12]
    {
        assert_ne!(e(f), Action::Envoyer);
    }
    assert_ne!(decide(&auto(), &case(), 3, 1), Action::Envoyer);
    assert_ne!(
        decide(
            &Mandate {
                max_per_day: 999,
                ..auto()
            },
            &case(),
            10,
            1
        ),
        Action::Envoyer
    );
}
#[test]
fn c13_rappels_et_journee() {
    assert_eq!(reminders(100, 95), [97, 99]);
    let t = |n: &str, d, h, v| Task {
        name: n.into(),
        days_left: d,
        hours: h,
        value: v,
    };
    let l = [
        t("bourse", 20, 2, 9),
        t("stage", 1, 2, 5),
        t("passé", -1, 1, 99),
        t("long", 30, 8, 10),
    ];
    assert_eq!(
        day_plan(&l, 4)
            .iter()
            .map(|x| x.name.as_str())
            .collect::<Vec<_>>(),
        ["stage", "bourse"]
    );
}
#[test]
fn c14_visites_des_sources() {
    assert_eq!(
        (
            next_visit(24, 3, false, 6),
            next_visit(24, 0, false, 6),
            next_visit(24, 0, true, 6)
        ),
        (12, 36, 48)
    );
    assert_eq!(
        (next_visit(6, 9, false, 24), next_visit(300, 0, true, 6)),
        (24, 336)
    );
}
