use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::{Host, Url};

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum NetError {
    #[error("adresse invalide")]
    Invalid,
    #[error("seuls http et https sont permis")]
    Scheme,
    #[error("identifiants interdits dans l'adresse")]
    Credentials,
    #[error("adresse interne refusée")]
    Private,
}

/// Contrôle avant la requête, puis à chaque redirection.
pub fn check_url(s: &str) -> Result<Url, NetError> {
    let u = Url::parse(s).map_err(|_| NetError::Invalid)?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err(NetError::Scheme);
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err(NetError::Credentials);
    }
    match u.host() {
        Some(Host::Ipv4(ip)) => check_ip(ip.into())?,
        Some(Host::Ipv6(ip)) => check_ip(ip.into())?,
        Some(Host::Domain(d)) => {
            let d = d.trim_end_matches('.');
            if d == "localhost"
                || d.ends_with(".localhost")
                || d.ends_with(".local")
                || d.ends_with(".internal")
            {
                return Err(NetError::Private);
            }
        }
        None => return Err(NetError::Invalid),
    }
    Ok(u)
}

/// À appeler sur CHAQUE adresse renvoyée par le DNS, puis se connecter à cette adresse.
pub fn check_ip(ip: IpAddr) -> Result<(), NetError> {
    let bad = match ip {
        IpAddr::V4(a) => bad_v4(a),
        IpAddr::V6(a) => bad_v6(a),
    };
    if bad {
        Err(NetError::Private)
    } else {
        Ok(())
    }
}
fn bad_v4(a: Ipv4Addr) -> bool {
    let o = a.octets();
    a.is_private()
        || a.is_loopback()
        || a.is_link_local()
        || a.is_broadcast()
        || a.is_documentation()
        || a.is_multicast()
        || o[0] == 0
        || o[0] >= 240
        || (o[0] == 100 && (64..128).contains(&o[1]))
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)
}
fn bad_v6(a: Ipv6Addr) -> bool {
    if let Some(v4) = a.to_ipv4() {
        return bad_v4(v4) || a.is_loopback() || a.is_unspecified();
    }
    let s = a.segments();
    let nat64 = s[0] == 0x64 && s[1] == 0xff9b;
    a.is_multicast()
        || (s[0] & 0xfe00) == 0xfc00
        || (s[0] & 0xffc0) == 0xfe80
        || s[0] == 0x2002
        || nat64
        || (s[0] == 0x2001 && s[1] == 0xdb8)
}

#[derive(Debug, Default)]
pub struct Robots {
    rules: Vec<(bool, String)>,
    delay: Option<f32>,
}
pub const MIN_DELAY_SECONDS: f32 = 2.0;
impl Robots {
    pub fn parse(txt: &str, agent: &str) -> Self {
        let agent = agent.to_lowercase();
        let (mut mine, mut any) = (Robots::default(), Robots::default());
        let (mut cur_mine, mut cur_any, mut in_rules, mut found) = (false, false, true, false);
        for line in txt.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once(':') else {
                continue;
            };
            let (k, v) = (k.trim().to_lowercase(), v.trim());
            if k == "user-agent" {
                if in_rules {
                    cur_mine = false;
                    cur_any = false;
                    in_rules = false;
                }
                let v = v.to_lowercase();
                if v == "*" {
                    cur_any = true;
                } else if !v.is_empty() && agent.contains(&v) {
                    cur_mine = true;
                    found = true;
                }
                continue;
            }
            in_rules = true;
            for (on, r) in [(cur_mine, &mut mine), (cur_any, &mut any)] {
                if !on {
                    continue;
                }
                match k.as_str() {
                    "allow" if !v.is_empty() => r.rules.push((true, v.into())),
                    "disallow" if !v.is_empty() => r.rules.push((false, v.into())),
                    "crawl-delay" => r.delay = v.parse().ok().filter(|d: &f32| d.is_finite()),
                    _ => {}
                }
            }
        }
        if found {
            mine
        } else {
            any
        }
    }
    /// La règle la plus longue gagne ; à égalité, l'autorisation gagne (RFC 9309).
    pub fn allowed(&self, path: &str) -> bool {
        self.rules
            .iter()
            .filter(|(_, p)| matches(p, path))
            .max_by_key(|(allow, p)| (p.len(), *allow))
            .is_none_or(|(allow, _)| *allow)
    }
    pub fn delay(&self) -> f32 {
        self.delay.unwrap_or(0.0).max(MIN_DELAY_SECONDS)
    }
}
fn matches(pattern: &str, path: &str) -> bool {
    let (p, end) = match pattern.strip_suffix('$') {
        Some(p) => (p, true),
        None => (pattern, false),
    };
    let mut parts = p.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = path.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    if parts.is_empty() {
        return !end || rest.is_empty();
    }
    for (i, part) in parts.iter().enumerate() {
        if i == parts.len() - 1 && end {
            return rest.ends_with(part);
        }
        match rest.find(part) {
            Some(k) => rest = &rest[k + part.len()..],
            None => return false,
        }
    }
    true
}
