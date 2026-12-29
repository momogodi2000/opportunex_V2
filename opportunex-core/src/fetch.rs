//! Lecture réseau des sources : adresses internes refusées (y compris après résolution
//! DNS et à chaque redirection), robots.txt respecté, taille et durée bornées.
use crate::{
    extract::{rss, FeedItem},
    net::{check_ip, check_url, Robots},
};
use reqwest::{
    blocking::Client,
    dns::{Addrs, Name, Resolve, Resolving},
    redirect::Policy,
};
use std::{
    io::Read,
    net::{SocketAddr, ToSocketAddrs},
    sync::Arc,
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

fn read(response: reqwest::blocking::Response) -> Result<String, FetchError> {
    let mut bytes = vec![];
    response
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| FetchError::Unreachable)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(FetchError::NoFeed);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Lit une page après avoir consulté robots.txt (RFC 9309).
fn get(client: &Client, url: &Url) -> Result<(Url, String), FetchError> {
    let robots_url = url.join("/robots.txt").map_err(|_| FetchError::Address)?;
    let response = client
        .get(robots_url)
        .send()
        .map_err(|_| FetchError::Unreachable)?;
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
    let response = client
        .get(url.clone())
        .send()
        .map_err(|_| FetchError::Unreachable)?;
    if !response.status().is_success() {
        return Err(FetchError::Unreachable);
    }
    let landed = response.url().clone();
    Ok((landed, read(response)?))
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

/// Depuis l'adresse d'un flux ou d'un site, rend le flux trouvé et ses annonces.
pub fn discover(address: &str) -> Result<(String, Vec<FeedItem>), FetchError> {
    let url = check_url(address.trim()).map_err(|_| FetchError::Address)?;
    let client = client()?;
    let (landed, body) = get(&client, &url)?;
    let direct = items(&body);
    if !direct.is_empty() {
        return Ok((url.to_string(), direct));
    }
    for link in feed_links(&landed, &body).into_iter().take(2) {
        let found = items(&get(&client, &link)?.1);
        if !found.is_empty() {
            return Ok((link.to_string(), found));
        }
    }
    Err(FetchError::NoFeed)
}
