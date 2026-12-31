//! Mises à jour annoncées par le portail officiel.
//!
//! Seul un manifeste signé (Ed25519, clé publique fixée à la compilation) permet de
//! télécharger : la version, l'adresse, la taille et l'empreinte viennent de lui seul.
//! Sans clé ou sans signature valide, la version est seulement signalée et le portail
//! s'ouvre dans le navigateur. Rien n'est jamais installé sans confirmation.
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use reqwest::{
    blocking::Client,
    header::{CONTENT_RANGE, RANGE},
    redirect::Policy,
    StatusCode,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use url::Url;

pub const APP: &str = "opportunex";
pub const ORIGIN: &str = "https://monthenetwork.com";
const MAX_ANSWER: u64 = 64 * 1024;
const MAX_PACKAGE: u64 = 1024 * 1024 * 1024;

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum UpdateError {
    #[error("portail injoignable")]
    Unreachable,
    #[error("réponse du portail refusée")]
    Invalid,
    #[error("téléchargement interrompu : il reprendra où il s'est arrêté")]
    Interrupted,
    #[error("le fichier reçu ne correspond pas au manifeste signé")]
    Mismatch,
    #[error("enregistrement impossible")]
    Disk,
}
impl UpdateError {
    pub fn code(&self) -> &'static str {
        match self {
            UpdateError::Unreachable => "updatedown",
            UpdateError::Invalid => "updateinvalid",
            UpdateError::Interrupted => "updatecut",
            UpdateError::Mismatch => "updatemismatch",
            UpdateError::Disk => "disk",
        }
    }
}

/// Plateforme pour laquelle le portail publie des paquets.
pub fn platform() -> Option<&'static str> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Some("windows-x64")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux-x64")
    } else {
        None
    }
}

/// Clé publique fixée à la compilation : 32 octets bruts en base64.
pub fn public_key(text: Option<&str>) -> Option<VerifyingKey> {
    let bytes: [u8; 32] = STANDARD.decode(text?.trim()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()
}

type Version<'a> = ([u64; 3], Vec<&'a str>);

fn version(text: &str) -> Option<Version<'_>> {
    let text = text.split('+').next()?;
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, pre.split('.').collect()),
        None => (text, vec![]),
    };
    if pre
        .iter()
        .any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
    {
        return None;
    }
    let mut numbers = [0; 3];
    let mut parts = core.split('.');
    for n in &mut numbers {
        let part = parts.next()?;
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *n = part.parse().ok()?;
    }
    parts.next().is_none().then_some((numbers, pre))
}

/// `a` est strictement plus récente que `b` (ordre SemVer). Illisible : jamais.
pub fn newer(a: &str, b: &str) -> bool {
    use std::cmp::Ordering;
    let (Some((a, ap)), Some((b, bp))) = (version(a), version(b)) else {
        return false;
    };
    if a != b {
        return a > b;
    }
    match (ap.is_empty(), bp.is_empty()) {
        (true, true) => false,
        (true, false) => true,
        (false, true) => false,
        (false, false) => {
            for (x, y) in ap.iter().zip(&bp) {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order == Ordering::Greater;
                }
            }
            ap.len() > bp.len()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}
impl Asset {
    /// Nom simple, adresse relative au portail, taille et empreinte plausibles.
    fn valid(&self) -> bool {
        let name = !self.name.starts_with('.')
            && self.name.len() <= 128
            && self
                .name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._- ".contains(c));
        name && self.url.starts_with('/')
            && !self.url.starts_with("//")
            && !self.url.contains('\\')
            && (1..=MAX_PACKAGE).contains(&self.size)
            && self.sha256.len() == 64
            && self
                .sha256
                .chars()
                .all(|c| matches!(c, '0'..='9' | 'a'..='f'))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Trust {
    Signed,
    Unsigned,
    Invalid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub version: String,
    /// Texte non signé, à afficher tel quel.
    pub notes: String,
    pub mandatory: bool,
    pub trust: Trust,
    /// Vide tant que le manifeste n'est pas signé.
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// Le portail publie au moins une version pour ce canal et cette plateforme.
    pub available: bool,
    pub update: Option<Update>,
}

/// Ce que l'application demande : rien d'autre n'est envoyé.
#[derive(Debug, Clone, Copy)]
pub struct Query<'a> {
    pub platform: &'a str,
    pub current: &'a str,
    pub channel: &'a str,
}

#[derive(Deserialize)]
struct Answer {
    app: String,
    platform: String,
    channel: String,
    available: bool,
    release: Option<Release>,
    manifest: Option<String>,
    signature: Option<String>,
}
#[derive(Deserialize)]
struct Release {
    version: String,
    #[serde(default)]
    notes: String,
}
#[derive(Deserialize)]
struct Manifest {
    app: String,
    platform: String,
    channel: String,
    version: String,
    #[serde(default)]
    mandatory: bool,
    #[serde(default)]
    min_supported: Option<String>,
    assets: Vec<Asset>,
}

/// Juge la réponse du portail. Refuse une autre application, plateforme ou un autre
/// canal, les retours en arrière, et les préversions sur le canal stable.
pub fn evaluate(
    body: &str,
    query: Query<'_>,
    key: Option<&VerifyingKey>,
) -> Result<Check, UpdateError> {
    let answer: Answer = serde_json::from_str(body).map_err(|_| UpdateError::Invalid)?;
    let ours = |app: &str, platform: &str, channel: &str| {
        app == APP && platform == query.platform && channel == query.channel
    };
    if !ours(&answer.app, &answer.platform, &answer.channel) {
        return Err(UpdateError::Invalid);
    }
    let offered = |v: &str| {
        newer(v, query.current)
            && (query.channel != "stable" || version(v).is_some_and(|(_, pre)| pre.is_empty()))
    };
    let mut check = Check {
        available: answer.available,
        update: None,
    };
    let notes = answer
        .release
        .as_ref()
        .map(|r| r.notes.chars().take(4000).collect::<String>())
        .unwrap_or_default();
    let signed = match (key, &answer.manifest, &answer.signature) {
        (Some(key), Some(manifest), Some(signature)) => {
            let authentic = STANDARD
                .decode(signature)
                .ok()
                .and_then(|b| <[u8; 64]>::try_from(b).ok())
                .is_some_and(|b| {
                    key.verify_strict(manifest.as_bytes(), &Signature::from_bytes(&b))
                        .is_ok()
                });
            Some(authentic.then_some(manifest))
        }
        _ => None,
    };
    if let Some(Some(manifest)) = signed {
        let m: Manifest = serde_json::from_str(manifest).map_err(|_| UpdateError::Invalid)?;
        if !ours(&m.app, &m.platform, &m.channel)
            || version(&m.version).is_none()
            || m.assets.is_empty()
            || !m.assets.iter().all(Asset::valid)
        {
            return Err(UpdateError::Invalid);
        }
        if offered(&m.version) {
            check.update = Some(Update {
                mandatory: m.mandatory
                    || m.min_supported
                        .is_some_and(|least| newer(&least, query.current)),
                version: m.version,
                notes,
                trust: Trust::Signed,
                assets: m.assets,
            });
        }
    } else if let Some(release) = answer.release.filter(|r| offered(&r.version)) {
        check.update = Some(Update {
            version: release.version,
            notes,
            mandatory: false,
            trust: if signed.is_some() {
                Trust::Invalid
            } else {
                Trust::Unsigned
            },
            assets: vec![],
        });
    }
    Ok(check)
}

/// Famille de paquet qui convient à l'installation en cours.
pub fn package_kind() -> Option<&'static str> {
    if cfg!(windows) {
        Some(".exe")
    } else if std::env::var_os("APPIMAGE").is_some() {
        Some(".AppImage")
    } else if Path::new("/etc/debian_version").exists() {
        Some(".deb")
    } else if Path::new("/etc/redhat-release").exists() {
        Some(".rpm")
    } else {
        Some(".AppImage")
    }
}

/// Le paquet du manifeste qui convient, s'il y en a un.
pub fn pick<'a>(assets: &'a [Asset], kind: &str) -> Option<&'a Asset> {
    assets.iter().find(|a| a.name.ends_with(kind))
}

fn client(https_only: bool, timeout: Duration) -> Result<Client, UpdateError> {
    Client::builder()
        .user_agent(concat!("Opportunex/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .redirect(Policy::custom(move |a| {
            if a.previous().len() > 5 || (https_only && a.url().scheme() != "https") {
                a.error("redirection refusée")
            } else {
                a.follow()
            }
        }))
        .build()
        .map_err(|_| UpdateError::Unreachable)
}

/// Interroge le portail officiel.
pub fn check(query: Query<'_>, key: Option<&VerifyingKey>) -> Result<Check, UpdateError> {
    let mut url =
        Url::parse(&format!("{ORIGIN}/api/v1/releases/{APP}")).map_err(|_| UpdateError::Invalid)?;
    url.query_pairs_mut()
        .append_pair("platform", query.platform)
        .append_pair("current", query.current)
        .append_pair("channel", query.channel);
    let reply = client(true, Duration::from_secs(15))?
        .get(url)
        .send()
        .map_err(|_| UpdateError::Unreachable)?;
    if !reply.status().is_success() {
        return Err(UpdateError::Unreachable);
    }
    let mut body = String::new();
    reply
        .take(MAX_ANSWER + 1)
        .read_to_string(&mut body)
        .map_err(|_| UpdateError::Unreachable)?;
    if body.len() as u64 > MAX_ANSWER {
        return Err(UpdateError::Invalid);
    }
    evaluate(&body, query, key)
}

/// Le fichier a la taille et l'empreinte annoncées.
pub fn verified(file: &Path, asset: &Asset) -> bool {
    let read = || -> std::io::Result<bool> {
        let mut file = File::open(file)?;
        if file.metadata()?.len() != asset.size {
            return Ok(false);
        }
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        Ok(hex::encode(hash.finalize()) == asset.sha256)
    };
    read().unwrap_or(false)
}

/// Télécharge dans `folder`, reprend un fichier partiel, et ne rend le chemin qu'après
/// vérification de la taille et du SHA-256.
pub fn download(
    base: &Url,
    asset: &Asset,
    folder: &Path,
    progress: &dyn Fn(u64),
) -> Result<PathBuf, UpdateError> {
    if !asset.valid() {
        return Err(UpdateError::Invalid);
    }
    let url = base.join(&asset.url).map_err(|_| UpdateError::Invalid)?;
    if url.origin() != base.origin() {
        return Err(UpdateError::Invalid);
    }
    let disk = |_| UpdateError::Disk;
    fs::create_dir_all(folder).map_err(disk)?;
    let done = folder.join(&asset.name);
    if verified(&done, asset) {
        progress(asset.size);
        return Ok(done);
    }
    // L'empreinte dans le nom évite de reprendre le fichier d'une autre version.
    let part = folder.join(format!("{}.{}.part", asset.name, &asset.sha256[..16]));
    let mut have = fs::metadata(&part).map_or(0, |m| m.len());
    if have > asset.size {
        have = 0;
    }
    if have < asset.size {
        let https = base.scheme() == "https";
        let mut request = client(https, Duration::from_secs(3600))?.get(url);
        if have > 0 {
            request = request.header(RANGE, format!("bytes={have}-"));
        }
        let mut reply = request.send().map_err(|_| UpdateError::Interrupted)?;
        let resumed = reply.status() == StatusCode::PARTIAL_CONTENT
            && reply
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with(&format!("bytes {have}-")));
        if !resumed {
            if reply.status() != StatusCode::OK {
                if reply.status() == StatusCode::RANGE_NOT_SATISFIABLE {
                    let _ = fs::remove_file(&part);
                }
                return Err(UpdateError::Unreachable);
            }
            have = 0;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(&part)
            .map_err(disk)?;
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let n = reply
                .read(&mut buffer)
                .map_err(|_| UpdateError::Interrupted)?;
            if n == 0 {
                break;
            }
            have += n as u64;
            if have > asset.size {
                drop(file);
                let _ = fs::remove_file(&part);
                return Err(UpdateError::Mismatch);
            }
            file.write_all(&buffer[..n]).map_err(disk)?;
            progress(have);
        }
        file.sync_all().map_err(disk)?;
        if have < asset.size {
            return Err(UpdateError::Interrupted);
        }
    }
    if !verified(&part, asset) {
        let _ = fs::remove_file(&part);
        return Err(UpdateError::Mismatch);
    }
    fs::rename(&part, &done).map_err(disk)?;
    Ok(done)
}
