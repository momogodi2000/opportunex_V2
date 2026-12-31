//! Import d'un CV. Le fichier choisi est analysé dans un processus séparé, limité dans
//! le temps : un fichier malveillant ou cassé ne peut pas bloquer l'application.
use crate::{
    work::{same_session, session_id, with},
    App, Failure,
};
use opportunex_core::{
    account::AccountError,
    fetch,
    import::{self, Chosen, Proposal, StoredFile},
    links::{self, Suggested},
    maincv::{self, MainCv},
    profile::{self, Skill},
};
use std::sync::Arc;
use tauri::State;

type Result<T> = std::result::Result<T, Failure>;
type Shared<'a> = State<'a, Arc<App>>;

const WORKER: &str = "--lire-cv";
/// Sépare le résultat de ce qu'une bibliothèque écrirait sur la sortie.
const MARK: &str = "\u{1e}OPX\u{1e}";

fn codes(code: &str) -> &'static str {
    match code {
        "cvsize" => "cvsize",
        "cvempty" => "cvempty",
        _ => "cvformat",
    }
}

/// Si l'exécutable a été lancé pour lire un CV : lit l'entrée, répond et rend `true`.
pub fn worker() -> bool {
    use std::io::{Read, Write};
    if std::env::args().nth(1).as_deref() != Some(WORKER) {
        return false;
    }
    let mut bytes = Vec::new();
    let limit = import::MAX_BYTES as u64 + 1;
    let answer = match std::io::stdin().take(limit).read_to_end(&mut bytes) {
        Ok(_) => import::text(&bytes).map_err(|e| e.code()),
        Err(_) => Err("cvformat"),
    };
    let json = serde_json::to_string(&answer).unwrap_or_default();
    let _ = write!(std::io::stdout(), "{MARK}{json}");
    true
}

#[cfg(desktop)]
pub(crate) fn read_text(bytes: Vec<u8>) -> Result<String> {
    use std::{
        io::{Read, Write},
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let internal = |_| Failure::code("internal");
    let mut command = Command::new(std::env::current_exe().map_err(internal)?);
    command
        .arg(WORKER)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // sans fenêtre de console
    }
    let mut child = command.spawn().map_err(internal)?;
    let (Some(mut input), Some(mut output)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(Failure::code("internal"));
    };
    let writer = std::thread::spawn(move || input.write_all(&bytes));
    let reader = std::thread::spawn(move || {
        let mut out = String::new();
        output.read_to_string(&mut out).map(|_| out)
    });
    let deadline = Instant::now() + Duration::from_secs(30);
    while child.try_wait().map_err(internal)?.is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::code("cvformat"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = writer.join();
    // Un processus tombé ne rend aucune marque : le fichier est refusé.
    let out = reader.join().ok().and_then(|r| r.ok()).unwrap_or_default();
    let answer: std::result::Result<String, String> = out
        .rsplit_once(MARK)
        .and_then(|(_, json)| serde_json::from_str(json).ok())
        .ok_or(Failure::code("cvformat"))?;
    answer.map_err(|code| Failure::code(codes(&code)))
}

#[cfg(not(desktop))]
pub(crate) fn read_text(bytes: Vec<u8>) -> Result<String> {
    std::thread::spawn(move || import::text(&bytes))
        .join()
        .map_err(|_| Failure::code("cvformat"))?
        .map_err(|e| Failure::code(codes(e.code())))
}

#[derive(serde::Serialize)]
pub struct Read {
    proposal: Proposal,
    /// Renseigné quand le CV est assez complet pour devenir le CV principal.
    main: Option<MainCv>,
}

/// Lit le texte, propose les champs et retient le CV s'il est exploitable.
fn understand(a: &App, name: &str, bytes: &[u8], text: &str) -> Result<Read> {
    let proposal = import::propose(&a.data, text);
    let main = with(a, |s| {
        if !maincv::good(&proposal) {
            return Ok(None);
        }
        let now = crate::now();
        import::keep(&s.store, name, bytes, now).map_err(AccountError::from)?;
        let cv = maincv::set(&s.store, &a.data, name, text, &proposal, now)
            .map_err(AccountError::from)?;
        Ok(Some(cv))
    })?;
    Ok(Read { proposal, main })
}

#[tauri::command]
pub async fn cv_read(app: Shared<'_>, file: Vec<u8>, name: String) -> Result<Read> {
    crate::blocking(app, move |a| {
        with(a, |_| Ok(()))?;
        let text = read_text(file.clone())?;
        let name: String = name.chars().take(200).collect();
        understand(a, &name, &file, &text)
    })
    .await
}

/// CV écrit ou collé par la personne.
#[tauri::command]
pub async fn cv_text(app: Shared<'_>, text: String) -> Result<Read> {
    crate::blocking(app, move |a| {
        with(a, |_| Ok(()))?;
        if text.len() > 100_000 {
            return Err(Failure::code("cvsize"));
        }
        if text.chars().filter(|c| c.is_alphabetic()).count() < 20 {
            return Err(Failure::code("cvempty"));
        }
        understand(a, "cv.txt", text.as_bytes(), &text)
    })
    .await
}

#[tauri::command]
pub fn cv_main(app: Shared<'_>) -> Result<Option<MainCv>> {
    with(&app, |s| {
        Ok(maincv::get(&s.store).map_err(AccountError::from)?)
    })
}

#[tauri::command]
pub fn cv_main_clear(app: Shared<'_>) -> Result<()> {
    with(&app, |s| {
        Ok(maincv::clear(&s.store).map_err(AccountError::from)?)
    })
}

/// Lit les liens publics du profil et propose des compétences ; rien n'est ajouté d'office.
#[tauri::command]
pub async fn links_read(app: Shared<'_>) -> Result<Vec<Suggested>> {
    crate::blocking(app, move |a| {
        let id = session_id(a)?;
        let who = same_session(a, &id, |s| Ok(profile::load(&s.store)?))?;
        let addresses = links::addresses(&who);
        if addresses.is_empty() {
            return Err(Failure::code("nolinks"));
        }
        let mut found = vec![];
        let mut failed = None;
        for address in &addresses {
            match fetch::page(address) {
                Ok(body) => links::suggest(&a.data, &who, address, &body, &mut found),
                Err(e) => failed = Some(e),
            }
        }
        match failed {
            Some(e) if found.is_empty() => Err(e.into()),
            _ => Ok(found),
        }
    })
    .await
}

#[tauri::command]
pub fn skills_add(app: Shared<'_>, names: Vec<String>) -> Result<()> {
    if names.len() > 40 || names.iter().any(|n| n.len() > 60) {
        return Err(Failure::code("input"));
    }
    with(&app, |s| {
        let skills = names
            .into_iter()
            .map(|name| Skill {
                name,
                ..Skill::default()
            })
            .collect();
        import::apply(
            &s.store,
            Chosen {
                skills,
                ..Chosen::default()
            },
        )?;
        Ok(())
    })
}

/// Ajoute ce qui a été coché ; `keep` contient le fichier si la personne veut le garder.
#[tauri::command]
pub fn cv_apply(
    app: Shared<'_>,
    chosen: Chosen,
    name: String,
    keep: Option<Vec<u8>>,
) -> Result<()> {
    if keep.as_ref().is_some_and(|k| k.len() > import::MAX_BYTES) {
        return Err(Failure::code("cvsize"));
    }
    with(&app, |s| {
        import::apply(&s.store, chosen)?;
        if let Some(bytes) = &keep {
            let name: String = name.chars().take(200).collect();
            import::keep(&s.store, &name, bytes, crate::now()).map_err(AccountError::from)?;
        }
        Ok(())
    })
}

#[tauri::command]
pub fn cv_files(app: Shared<'_>) -> Result<Vec<StoredFile>> {
    with(&app, |s| {
        Ok(import::files(&s.store).map_err(AccountError::from)?)
    })
}

#[tauri::command]
pub fn cv_file_remove(app: Shared<'_>, file: i64) -> Result<()> {
    with(&app, |s| {
        Ok(import::remove_file(&s.store, file).map_err(AccountError::from)?)
    })
}
