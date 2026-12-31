//! Les exercices « Se protéger » sont corrigés par le bouclier : leur texte doit donner la leçon voulue.
use opportunex_core::scam::{analyse, Context, Level};

#[test]
fn a02_les_exercices_donnent_le_corrige_attendu() {
    use Level::{AucunSignal as Calm, Prudence as Care, RisqueEleve as High};
    for file in [
        include_str!("../../apps/bureau-mobile/lib/fr.json"),
        include_str!("../../apps/bureau-mobile/lib/en.json"),
    ] {
        let words: std::collections::HashMap<String, String> = serde_json::from_str(file).unwrap();
        for (n, expected) in [High, Care, Calm, High, Care, Calm].into_iter().enumerate() {
            let text = &words[&format!("ex{}", n + 1)];
            let report = analyse(&Context {
                text,
                url: None,
                official_domains: &[],
            });
            assert_eq!(report.level, expected, "{text}");
        }
    }
}
