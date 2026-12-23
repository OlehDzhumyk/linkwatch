//! A plain `http://host[:port][/path]` URL: `[router] upnp_url` in the config, and the router
//! client of the extension.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpUrl {
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl HttpUrl {
    pub fn base_string(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }

    pub fn with_path(&self, raw_path: &str) -> Self {
        let p = raw_path.trim();
        let path = if p.is_empty() {
            "/".to_string()
        } else if let Some(rest) = p.strip_prefix("http://") {
            match rest.find('/') {
                Some(i) => rest[i..].to_string(),
                None => "/".to_string(),
            }
        } else if p.starts_with('/') {
            p.to_string()
        } else {
            let base_dir = match self.path.rfind('/') {
                Some(i) => &self.path[..=i],
                None => "/",
            };
            format!("{base_dir}{p}")
        };
        Self { host: self.host.clone(), port: self.port, path }
    }
}

/// Parses a plain `http://host[:port][/path]` URL. The error is a fixed text.
pub fn parse_http_url(url: &str) -> anyhow::Result<HttpUrl> {
    let trimmed = url.trim();
    let rest = trimmed.strip_prefix("http://").ok_or_else(|| anyhow::anyhow!("the router URL must start with http://"))?;
    anyhow::ensure!(!rest.bytes().any(|b| b.is_ascii_control() || b == b' '), "the router URL has a space or a control character");
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    anyhow::ensure!(!authority.is_empty() && !authority.contains('@'), "the router URL has no valid host (a user name is not permitted)");
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => {
            anyhow::ensure!(!h.is_empty(), "the router URL has no host");
            let port: u16 = p.parse().map_err(|_| anyhow::anyhow!("the port in the router URL is not valid"))?;
            (h.to_string(), port)
        }
        None => (authority.to_string(), 80),
    };
    Ok(HttpUrl { host, port, path: if path.is_empty() { "/".into() } else { path.into() } })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_http_url_and_relative_control_paths() {
        let u = parse_http_url("http://192.168.0.1:49152/IGDdevicedesc.xml").unwrap();
        assert_eq!(u.host, "192.168.0.1");
        assert_eq!(u.port, 49152);
        assert_eq!(u.path, "/IGDdevicedesc.xml");
        assert_eq!(u.with_path("/upnp/control/WANCommonInterfaceConfig0").path, "/upnp/control/WANCommonInterfaceConfig0");
        assert_eq!(u.with_path("ctl/WAN").path, "/ctl/WAN");
        assert!(parse_http_url("https://192.168.0.1/").is_err());
        assert!(parse_http_url("http://user:pw@192.168.0.1/").is_err());
    }
}
