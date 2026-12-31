//! Lecture réseau des sources : adresses internes refusées (y compris après résolution
//! DNS et à chaque redirection), robots.txt respecté, taille et durée bornées.
use crate::{
    extract::{json_ld, rss, FeedItem},
    net::{check_ip, check_url, Robots},
};
use reqwest::{
    blocking::{Client, Response},
    dns::{Addrs, Name, Resolve, Resolving},
    header::{HeaderName, ETAG, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED, RETRY_AFTER},
    redirect::Policy,
    StatusCode,
};
use std::{
    collections::BTreeMap,
    io::Read,
    net::{SocketAddr, ToSocketAddrs},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use url::Url;

const AGENT: &str = "Opportunex";
const MAX_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    #[error("adresse refusée")]
    Address,
    #[error("site injoignable")]
    Unreachable,
    #[error("la source interdit la lecture automatique")]
    Forbidden,
    #[error("aucun flux RSS ou Atom avec des annonces à cette adresse")]
    NoFeed,
}
impl FetchError {
    pub fn code(&self) -> &'static str {
        match self {
            FetchError::Address => "address",
            FetchError::Unreachable => "unreachable",
            FetchError::Forbidden => "forbidden",
            FetchError::NoFeed => "nofeed",
        }
    }
}

/// Ne rend que des adresses publiques : la connexion se fait sur ce qui a été vérifié.
struct PublicOnly;
impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let found: Vec<SocketAddr> = (host.as_str(), 0)
                .to_socket_addrs()?
                .filter(|a| check_ip(a.ip()).is_ok())
                .collect();
            if found.is_empty() {
                return Err("aucune adresse publique".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

fn client() -> Result<Client, FetchError> {
    Client::builder()
        .user_agent(concat!("Opportunex/", env!("CARGO_PKG_VERSION")))
        .dns_resolver(Arc::new(PublicOnly))
        // Un mandataire résoudrait les noms à notre place, sans contrôle.
        .no_proxy()
        .timeout(Duration::from_secs(20))
        .redirect(Policy::custom(|a| {
            if a.previous().len() > 5 || check_url(a.url().as_str()).is_err() {
                a.error("redirection refusée")
            } else {
                a.follow()
            }
        }))
        .build()
        .map_err(|_| FetchError::Unreachable)
}

static RECEIVED: AtomicU64 = AtomicU64::new(0);

/// Octets de contenu reçus depuis le dernier appel.
pub fn take_received() -> u64 {
    RECEIVED.swap(0, Ordering::Relaxed)
}

fn read(response: reqwest::blocking::Response) -> Result<String, FetchError> {
    let mut bytes = vec![];
    response
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| FetchError::Unreachable)?;
    RECEIVED.fetch_add(bytes.len() as u64, Ordering::Relaxed);
    if bytes.len() as u64 > MAX_BYTES {
        return Err(FetchError::NoFeed);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Au plus trois essais, et jamais d'attente de plus de trente secondes.
const ATTEMPTS: u32 = 3;
const LONGEST_WAIT: u64 = 30;
/// Au-delà, la réponse n'est pas gardée pour la prochaine lecture.
const CACHED_BYTES: usize = 1024 * 1024;

/// Délai avant un nouvel essai après une panne passagère ; `None` : ne pas insister.
/// `status` est vide quand la connexion elle-même a échoué.
pub fn retry_delay(
    status: Option<u16>,
    retry_after: Option<u64>,
    attempt: u32,
) -> Option<Duration> {
    if attempt >= ATTEMPTS || !matches!(status, None | Some(408 | 429 | 502 | 503 | 504)) {
        return None;
    }
    match retry_after {
        // Le site demande d'attendre plus longtemps : on reviendra au prochain passage.
        Some(s) if s > LONGEST_WAIT => None,
        Some(s) => Some(Duration::from_secs(s)),
        None => Some(Duration::from_secs(u64::from(attempt * attempt))),
    }
}

/// Réponse gardée pour ne pas retélécharger ce qui n'a pas changé (RFC 9110).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cached {
    pub etag: Option<String>,
    pub modified: Option<String>,
    pub body: String,
    /// Le site a répondu « inchangé » à cette lecture.
    pub reused: bool,
}
/// Réponses gardées d'une source, par adresse lue.
pub type Cache = BTreeMap<String, Cached>;

fn header(response: &Response, name: HeaderName) -> Option<String> {
    Some(response.headers().get(name)?.to_str().ok()?.to_string())
}

fn send(client: &Client, url: &Url, prior: Option<&Cached>) -> Result<Response, FetchError> {
    let mut attempt = 1;
    loop {
        let mut request = client.get(url.clone());
        if let Some(c) = prior {
            if let Some(tag) = &c.etag {
                request = request.header(IF_NONE_MATCH, tag);
            }
            if let Some(date) = &c.modified {
                request = request.header(IF_MODIFIED_SINCE, date);
            }
        }
        let sent = request.send();
        let wait = match &sent {
            Ok(r) => retry_delay(
                Some(r.status().as_u16()),
                header(r, RETRY_AFTER).and_then(|v| v.parse().ok()),
                attempt,
            ),
            // Un site qui n'a pas répondu à temps n'est pas sollicité de nouveau.
            Err(e) if e.is_connect() && !e.is_timeout() => retry_delay(None, None, attempt),
            Err(_) => None,
        };
        let Some(wait) = wait else {
            return sent.map_err(|_| FetchError::Unreachable);
        };
        std::thread::sleep(wait);
        attempt += 1;
    }
}

/// Lit une page après avoir consulté robots.txt (RFC 9309).
fn get(
    client: &Client,
    url: &Url,
    prior: &Cache,
    kept: &mut Cache,
) -> Result<(Url, String), FetchError> {
    let robots_url = url.join("/robots.txt").map_err(|_| FetchError::Address)?;
    let response = send(client, &robots_url, None)?;
    let status = response.status();
    if status.is_server_error() {
        return Err(FetchError::Forbidden);
    }
    let robots = if status.is_success() {
        Robots::parse(&read(response)?, AGENT)
    } else {
        Robots::default()
    };
    let path = match url.query() {
        Some(q) => format!("{}?{q}", url.path()),
        None => url.path().to_string(),
    };
    if !robots.allowed(&path) {
        return Err(FetchError::Forbidden);
    }
    std::thread::sleep(Duration::from_secs_f32(robots.delay().min(10.0)));
    let before = prior.get(url.as_str());
    let response = send(client, url, before)?;
    let landed = response.url().clone();
    if response.status() == StatusCode::NOT_MODIFIED {
        let before = before.ok_or(FetchError::Unreachable)?;
        kept.insert(
            url.to_string(),
            Cached {
                reused: true,
                ..before.clone()
            },
        );
        return Ok((landed, before.body.clone()));
    }
    if !response.status().is_success() {
        return Err(FetchError::Unreachable);
    }
    let (etag, modified) = (header(&response, ETAG), header(&response, LAST_MODIFIED));
    let body = read(response)?;
    if (etag.is_some() || modified.is_some()) && body.len() <= CACHED_BYTES {
        kept.insert(
            url.to_string(),
            Cached {
                etag,
                modified,
                body: body.clone(),
                reused: false,
            },
        );
    }
    Ok((landed, body))
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let start = lower.find(&format!("{name}="))? + name.len() + 1;
    let quote = tag[start..].chars().next()?;
    if !matches!(quote, '"' | '\'') {
        return None;
    }
    let rest = &tag[start + 1..];
    Some(rest[..rest.find(quote)?].replace("&amp;", "&"))
}

/// Adresses des flux annoncés par une page HTML.
pub fn feed_links(base: &Url, html: &str) -> Vec<Url> {
    html.split('<')
        .filter(|t| t.to_ascii_lowercase().starts_with("link "))
        .filter_map(|t| {
            let t = &t[..t.find('>')?];
            let kind = attribute(t, "type")?.to_ascii_lowercase();
            if !matches!(
                kind.as_str(),
                "application/rss+xml" | "application/atom+xml"
            ) {
                return None;
            }
            base.join(&attribute(t, "href")?).ok()
        })
        .filter(|u| check_url(u.as_str()).is_ok() && !u.path().contains("comments"))
        .collect()
}

fn items(body: &str) -> Vec<FeedItem> {
    rss(body.trim_start_matches('\u{feff}').trim_start()).unwrap_or_default()
}

/// Contenu d'une page publique, avec les mêmes protections que les sources.
pub fn page(address: &str) -> Result<String, FetchError> {
    let url = check_url(address.trim()).map_err(|_| FetchError::Address)?;
    let client = client()?;
    Ok(get(&client, &url, &Cache::new(), &mut Cache::new())?.1)
}

/// Depuis l'adresse d'un flux ou d'un site, rend le flux trouvé et ses annonces.
pub fn discover(address: &str) -> Result<(String, Vec<FeedItem>), FetchError> {
    discover_cached(address, &Cache::new()).map(|(url, items, _)| (url, items))
}

/// Comme [`discover`], avec les réponses gardées de la lecture précédente ; rend aussi
/// celles à garder. Faute de flux, les données structurées de la page sont lues.
pub fn discover_cached(
    address: &str,
    prior: &Cache,
) -> Result<(String, Vec<FeedItem>, Cache), FetchError> {
    let url = check_url(address.trim()).map_err(|_| FetchError::Address)?;
    let client = client()?;
    let mut kept = Cache::new();
    let (landed, body) = get(&client, &url, prior, &mut kept)?;
    let direct = items(&body);
    if !direct.is_empty() {
        return Ok((url.to_string(), direct, kept));
    }
    let mut failed = None;
    for link in feed_links(&landed, &body).into_iter().take(2) {
        match get(&client, &link, prior, &mut kept) {
            Ok((_, feed)) => {
                let found = items(&feed);
                if !found.is_empty() {
                    return Ok((link.to_string(), found, kept));
                }
            }
            Err(e) => failed = Some(e),
        }
    }
    let structured = json_ld(&body, &landed);
    if !structured.is_empty() {
        return Ok((url.to_string(), structured, kept));
    }
    Err(failed.unwrap_or(FetchError::NoFeed))
}
