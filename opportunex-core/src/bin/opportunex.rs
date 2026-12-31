use opportunex_core::{career, cv::Cv, data::Data, extract, query, scam, store::Store, vault};
use std::time::Instant;
const DOMAINS: &[&str] = &["campusfrance.org", "minfopra.gov.cm", "daad.de", "auf.org"];
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["comprendre", t] => println!("{}", serde_json::to_string_pretty(&query::interpret(t))?),
        ["verifier", t, rest @ ..] => println!("{}", serde_json::to_string_pretty(&scam::analyse(&scam::Context { text: t, url: rest.first().copied(), official_domains: DOMAINS }))?),
        ["date", t] => println!("{}", extract::deadline(t).display()),
        ["orienter", skills, rest @ ..] => {
            let d = Data::load()?;
            let b = career::Beginner { skills: d.skills_in(skills), interests: rest.iter().map(|s| s.to_string()).collect() };
            for p in career::orient(&d, &b, 3) {
                let j = d.jobs.iter().find(|j| j.id == p.job).expect("métier connu");
                println!("{} : {}/100\n  acquis : {}\n  à travailler : {}", j.name, p.score, p.have.join(", "), p.missing.join(", "));
                for s in career::plan(j, &p.missing, 10) { println!("  semaine {} : {}", s.week, s.task) }
            }
        }
        ["cv", json, docx, rest @ ..] => {
            let cv: Cv = serde_json::from_str(&std::fs::read_to_string(json)?)?;
            for r in cv.check() { println!("à corriger : {r}") }
            if let Some(n) = rest.first() { println!("{}", serde_json::to_string_pretty(&cv.coverage(&Data::load()?, n))?) }
            std::fs::write(docx, cv.docx()?)?;
        }
        ["mesurer", path] => bench(path)?,
        _ => eprintln!("opportunex comprendre <phrase> | verifier <annonce> [adresse] | date <texte> | orienter <compétences> [domaine] | cv <profil.json> <cv.docx> [annonce] | mesurer <fichier>"),
    }
    Ok(())
}
fn bench(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let t = Instant::now();
    let (h, _, _) = vault::create("une phrase longue 2026")?;
    println!("création du coffre : {} ms", t.elapsed().as_millis());
    let t = Instant::now();
    let k = vault::unlock(&h, "une phrase longue 2026")?;
    println!("ouverture du coffre : {} ms", t.elapsed().as_millis());
    let s = Store::open(path, &k)?;
    let topics = [
        "cybersécurité",
        "agriculture",
        "santé",
        "réseaux",
        "comptabilité",
        "enseignement",
        "énergie solaire",
        "couture",
    ];
    let t = Instant::now();
    s.c.execute_batch("BEGIN")?;
    for i in 0..100_000u32 {
        let m = topics[i as usize % topics.len()];
        s.add(
            &format!("https://source{}.example/a/{i}", i % 60),
            &format!("Opportunité {i} en {m}"),
            "Organisme de test",
            &format!(
                "Annonce synthétique numéro {i} sur le thème {m}, ville {}.",
                i % 200
            ),
            Some("2027-06-30"),
            0,
        )?;
    }
    s.c.execute_batch("COMMIT")?;
    println!(
        "100 000 annonces enregistrées : {} ms",
        t.elapsed().as_millis()
    );
    let mut v: Vec<f64> = (0..200)
        .map(|i| {
            let t = Instant::now();
            let r = s
                .search(&format!("{} ville {}", topics[i % 8], i), 50)
                .unwrap();
            assert!(!r.is_empty() || i % 8 != 0);
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    v.sort_by(f64::total_cmp);
    println!(
        "recherche ciblée : médiane {:.1} ms, 95e centile {:.1} ms",
        v[100], v[190]
    );
    let t = Instant::now();
    s.search("cybersécurité", 50)?;
    println!(
        "mot présent dans 12 500 annonces : {:.1} ms",
        t.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}
