//! CV inventé pour l'essai seulement.
use opportunex_core::{
    account::Accounts,
    cv::{Cv, Entry},
    data::Data,
    import::{self, Chosen, ImportError},
};

const CV: &str = "Awa Ndiaye Test
awa@exemple.org | https://github.com/awa-test | www.exemple.org

PROFIL
Comptable débutante.

Formation
Licence, Comptabilité, Université de Douala, 2024
BTS Gestion
Lycée Technique de Yaoundé, 2021

Expériences professionnelles
Assistante comptable - Cabinet Exemple, mars 2024 - août 2025
- Saisie des écritures
- Rapprochement bancaire
Stagiaire chez Boutique Test (2023)

Compétences
Outils : Excel, Sage ; Comptabilité SYSCOHADA

Langues
Français (C2), Anglais : courant

Certifications
Certificat Excel avancé
";

#[test]
fn m01_propositions_sans_invention() {
    let data = Data::load().unwrap();
    let p = import::propose(&data, CV);
    assert_eq!(p.name.as_ref().unwrap().value, "Awa Ndiaye Test");
    let links: Vec<_> = p.links.iter().map(|l| l.value.as_str()).collect();
    assert_eq!(
        links,
        ["https://github.com/awa-test", "https://www.exemple.org"]
    );

    let e: Vec<_> = p.education.iter().map(|f| &f.value).collect();
    assert_eq!(e.len(), 2);
    assert_eq!(
        (e[0].level.as_str(), e[0].field.as_str(), e[0].year),
        ("Licence", "Comptabilité", Some(2024))
    );
    assert_eq!(e[0].school, "Université de Douala");
    assert_eq!(
        (e[1].school.as_str(), e[1].year),
        ("Lycée Technique de Yaoundé", Some(2021))
    );

    let x: Vec<_> = p.experience.iter().map(|f| &f.value).collect();
    assert_eq!(x.len(), 2);
    assert_eq!(
        (x[0].role.as_str(), x[0].employer.as_str()),
        ("Assistante comptable", "Cabinet Exemple")
    );
    assert_eq!(
        (x[0].start.as_str(), x[0].end.as_str()),
        ("2024-03", "2025-08")
    );
    assert_eq!(
        x[0].missions,
        "Saisie des écritures\nRapprochement bancaire"
    );
    // Année seule : le mois n'est pas inventé.
    assert_eq!(
        (
            x[1].role.as_str(),
            x[1].employer.as_str(),
            x[1].start.as_str()
        ),
        ("Stagiaire", "Boutique Test", "")
    );

    let skills: Vec<_> = p.skills.iter().map(|f| f.value.name.as_str()).collect();
    for s in ["Excel", "Sage", "Comptabilité SYSCOHADA"] {
        assert!(skills.contains(&s), "{s} dans {skills:?}");
    }
    assert!(p.skills.iter().all(|s| s.value.level == 0));
    let languages: Vec<_> = p
        .languages
        .iter()
        .map(|f| (f.value.name.as_str(), f.value.cefr.as_str()))
        .collect();
    // « courant » n'est pas traduit en niveau CECRL.
    assert_eq!(languages, [("Français", "C2"), ("Anglais", "")]);
    assert_eq!(p.certifications[0].value, "Certificat Excel avancé");
}

#[test]
fn m02_formats_et_ajout_au_profil() {
    assert_eq!(import::text(CV.as_bytes()).unwrap(), CV);
    let docx = Cv {
        name: "Awa Ndiaye & Fils".into(),
        skills: vec!["Excel".into()],
        experience: vec![Entry {
            title: "Caissière".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
    .docx()
    .unwrap();
    let text = import::text(&docx).unwrap();
    assert!(
        text.contains("Awa Ndiaye & Fils\n") && text.contains("Caissière"),
        "{text}"
    );
    assert_eq!(
        import::text(b"PK\x03\x04 faux").unwrap_err(),
        ImportError::Format
    );
    assert_eq!(
        import::text(b"%PDF-1.7 tronque").unwrap_err(),
        ImportError::Format
    );
    assert_eq!(
        import::text(b"\0\x01\x02").unwrap_err(),
        ImportError::Format
    );
    assert_eq!(import::text(b"abc").unwrap_err(), ImportError::Empty);
    assert_eq!(
        import::text(&vec![b'a'; import::MAX_BYTES + 1]).unwrap_err(),
        ImportError::Size
    );

    let dir = std::env::temp_dir().join(format!("opx-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (s, _) = Accounts::new(&dir)
        .create("Essai", "", "une phrase assez longue")
        .unwrap();
    let p = import::propose(&Data::load().unwrap(), CV);
    let chosen = Chosen {
        skills: p.skills.iter().take(1).map(|f| f.value.clone()).collect(),
        experience: vec![p.experience[0].value.clone()],
        links: p.links.iter().map(|f| f.value.clone()).collect(),
        ..Default::default()
    };
    import::apply(&s.store, chosen.clone()).unwrap();
    let saved = import::apply(&s.store, chosen).unwrap();
    assert_eq!(
        (
            saved.skills.len(),
            saved.experience.len(),
            saved.education.len()
        ),
        (1, 1, 0)
    );
    assert_eq!(saved.links.github, "https://github.com/awa-test");
    assert_eq!(saved.name, "");

    import::keep(&s.store, "cv.txt", CV.as_bytes(), 1).unwrap();
    let files = import::files(&s.store).unwrap();
    assert_eq!((files.len(), files[0].size as usize), (1, CV.len()));
    import::remove_file(&s.store, files[0].id).unwrap();
    assert!(import::files(&s.store).unwrap().is_empty());
    drop(s);
    std::fs::remove_dir_all(dir).unwrap();
}

/// PDF minimal d'une page, construit ici avec des positions exactes.
fn pdf(lines: &[&str]) -> Vec<u8> {
    let mut content = String::from("BT /F1 12 Tf 14 TL 50 780 Td\n");
    for line in lines {
        content.push_str(&format!("({line}) Tj T*\n"));
    }
    content.push_str("ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut at = vec![];
    for (i, body) in objects.iter().enumerate() {
        at.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", i + 1));
    }
    let table = out.len();
    out.push_str("xref\n0 6\n0000000000 65535 f \n");
    for position in at {
        out.push_str(&format!("{position:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF"
    ));
    out.into_bytes()
}

#[test]
fn m03_pdf() {
    let text = import::text(&pdf(&["Awa Ndiaye Test", "Skills", "Excel, Sage"])).unwrap();
    let p = import::propose(&Data::load().unwrap(), &text);
    assert_eq!(p.name.unwrap().value, "Awa Ndiaye Test");
    assert!(p.skills.iter().any(|s| s.value.name == "Sage"), "{text:?}");
}
