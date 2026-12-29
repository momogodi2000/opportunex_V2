use opportunex_core::{
    account::Accounts,
    profile::{self, Language, ProfileError, Skill, UserProfile},
};
use std::path::PathBuf;

const PASSWORD: &str = "une phrase assez longue";

type Change = fn(&mut UserProfile);

fn root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("opx-profil-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn filled() -> UserProfile {
    UserProfile {
        name: "  Personne fictive ".into(),
        country: "Cameroun".into(),
        skills: vec![
            Skill {
                name: "Comptabilité".into(),
                level: 3,
                transversal: false,
            },
            Skill::default(),
        ],
        languages: vec![Language {
            name: "Français".into(),
            cefr: "C1".into(),
        }],
        goals: vec!["emploi".into(), "emploi".into()],
        ..Default::default()
    }
}

#[test]
fn p01_profil_sans_cv_conserve_apres_redemarrage() {
    let dir = root("p01");
    let (session, _) = Accounts::new(&dir).create("Essai", "", PASSWORD).unwrap();
    assert_eq!(
        profile::load(&session.store).unwrap(),
        UserProfile::default()
    );
    let saved = profile::save(&session.store, filled()).unwrap();
    assert_eq!(saved.name, "Personne fictive");
    assert_eq!(saved.skills.len(), 1);
    assert_eq!(saved.goals, ["emploi"]);
    let id = session.id.clone();
    drop(session);
    let again = Accounts::new(&dir).unlock(&id, PASSWORD, 0).unwrap();
    assert_eq!(profile::load(&again.store).unwrap(), saved);
    drop(again);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn p02_saisies_refusees_sans_rien_ecraser() {
    let dir = root("p02");
    let (session, _) = Accounts::new(&dir).create("Essai", "", PASSWORD).unwrap();
    let saved = profile::save(&session.store, filled()).unwrap();
    let cases: [(&str, Change); 4] = [
        ("links", |p| p.links.github = "javascript:alert(1)".into()),
        ("goals", |p| p.goals = vec!["inconnu".into()]),
        ("funding", |p| {
            p.project.min = Some(10);
            p.project.max = Some(5);
        }),
        ("experience", |p| {
            p.experience = vec![profile::Experience {
                start: "2025-13".into(),
                ..Default::default()
            }]
        }),
    ];
    for (field, change) in cases {
        let mut bad = saved.clone();
        change(&mut bad);
        match profile::save(&session.store, bad) {
            Err(ProfileError::Invalid(f)) => assert_eq!(f, field),
            other => panic!("{field} accepté : {other:?}"),
        }
    }
    assert_eq!(profile::load(&session.store).unwrap(), saved);
    session.store.set_setting("profile", "{illisible").unwrap();
    assert!(matches!(
        profile::save(&session.store, filled()),
        Err(ProfileError::Corrupt)
    ));
    drop(session);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn p03_resume_sans_invention_et_validation_retiree_si_les_faits_changent() {
    let dir = root("p03");
    let (session, _) = Accounts::new(&dir).create("Essai", "", PASSWORD).unwrap();
    assert_eq!(profile::summary(&UserProfile::default(), false), "");
    let mut p = profile::save(&session.store, filled()).unwrap();
    p.summary = profile::summary(&p, false);
    assert_eq!(
        p.summary,
        "Personne fictive — Cameroun\nCompétences : Comptabilité\nLangues : Français C1\nObjectifs : Trouver un emploi"
    );
    p.summary_validated = true;
    let mut p = profile::save(&session.store, p).unwrap();
    assert!(p.summary_validated);
    p.city = "Douala".into();
    assert!(!profile::save(&session.store, p).unwrap().summary_validated);
    drop(session);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn p04_completude() {
    let empty = profile::completeness(&UserProfile::default());
    assert_eq!((empty.percent, empty.missing.len()), (0, 9));
    let some = profile::completeness(&filled());
    assert!(some.percent > 0 && !some.missing.contains(&"country"));
    assert!(some.missing.contains(&"education"));
}
