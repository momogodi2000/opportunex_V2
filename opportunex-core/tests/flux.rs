//! Lit chaque flux du catalogue avec le lecteur de l'application. Réseau : à la demande,
//! `cargo test -p opportunex-core --test flux -- --ignored --nocapture`.
use opportunex_core::fetch;

#[test]
#[ignore = "contacte les sites du catalogue"]
fn chaque_flux_du_catalogue_se_lit() {
    // `OPX_CANDIDATS` : fichier au même format, pour essayer des sites avant de les ajouter.
    let text = std::env::var("OPX_CANDIDATS")
        .map(|p| std::fs::read_to_string(p).unwrap())
        .unwrap_or_else(|_| include_str!("../../data/sources.tsv").into());
    let feeds: Vec<(&str, &str)> = text
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            (f.len() == 8 && f[4] == "flux").then(|| (f[0], f[5]))
        })
        .collect();
    let failed: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = feeds
            .chunks(feeds.len().div_ceil(16))
            .map(|part| {
                s.spawn(move || {
                    part.iter()
                        .filter_map(|(id, url)| match fetch::discover(url) {
                            Ok((found, items)) => {
                                println!("LU {id} {} {found}", items.len());
                                None
                            }
                            Err(e) => Some(format!("ECHEC {id} {}", e.code())),
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    println!("{}", failed.join("\n"));
    println!("flux {} ; illisibles {}", feeds.len(), failed.len());
}
