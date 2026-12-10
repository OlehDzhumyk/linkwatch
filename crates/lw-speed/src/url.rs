//! The `http://` URL of a speed test and the target of a redirect.

use lw_model::{HostRole, Ipv4Scope};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[derive(Debug, PartialEq)]
pub(crate) struct Url {
    pub(crate) host: String,
    pub(crate) port: u16,
    /// Path plus query, always starting with '/'.
    pub(crate) path: String,
}

impl Url {
    pub(crate) fn host_header(&self) -> String {
        let h = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if self.port == 80 { h } else { format!("{h}:{}", self.port) }
    }
}

pub(crate) fn parse_url(s: &str) -> Result<Url, String> {
    let Some(rest) = s.strip_prefix("http://") else {
        return Err(if s.starts_with("https://") { "https_unsupported" } else { "bad_url" }.into());
    };
    let rest = rest.split('#').next().unwrap_or_default();
    let split = rest.find(['/', '?']).unwrap_or(rest.len());
    let (auth, path) = rest.split_at(split);
    let path = if path.is_empty() {
        "/".to_string()
    } else if path.starts_with('?') {
        format!("/{path}")
    } else {
        path.to_string()
    };
    if auth.is_empty() || auth.contains('@') || path.bytes().any(|b| b <= b' ' || b == 0x7f) {
        return Err("bad_url".into());
    }
    let (host, port) = if let Some(v6) = auth.strip_prefix('[') {
        let (h, after) = v6.split_once(']').ok_or_else(|| "bad_url".to_string())?;
        let port = match after.strip_prefix(':') {
            Some(p) => p.parse().map_err(|_| "bad_url".to_string())?,
            None if after.is_empty() => 80,
            None => return Err("bad_url".into()),
        };
        (h.to_string(), port)
    } else {
        match auth.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p.parse().map_err(|_| "bad_url".to_string())?),
            None => (auth.to_string(), 80),
        }
    };
    if host.is_empty() || port == 0 {
        return Err("bad_url".into());
    }
    Ok(Url { host, port, path })
}

pub(crate) fn resolve_location(base: &Url, loc: &str) -> Result<String, String> {
    let loc = loc.trim();
    if loc.starts_with("http://") {
        Ok(loc.to_string())
    } else if loc.starts_with("https://") {
        Err("redirect_to_https".into())
    } else if let Some(r) = loc.strip_prefix("//") {
        Ok(format!("http://{r}"))
    } else if loc.starts_with('/') {
        Ok(format!("http://{}{loc}", base.host_header()))
    } else if loc.contains("://") {
        Err("redirect_unsupported_scheme".into())
    } else {
        let path = base.path.split('?').next().unwrap_or("/");
        let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        Ok(format!("http://{}{dir}/{loc}", base.host_header()))
    }
}

/// True when a redirect may send the next GET to `ip`: a global address only (release security
/// review should 3). A redirect to the home network, the router or the host itself is refused.
/// IPv4 (also IPv4-mapped IPv6) uses the one scope rule, `HostRole::of_scope`.
pub(crate) fn public_target(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => v4_public(a),
        IpAddr::V6(a) => v6_public(a),
    }
}

fn v4_public(a: Ipv4Addr) -> bool {
    HostRole::of_scope(Ipv4Scope::of(a)) == HostRole::Public
}

/// lw-model has no IPv6 scope rule yet: only the global unicast block 2000::/3 (RFC 4291) is
/// public, and in it a 6to4 address (2002::/16) only when its embedded IPv4 address is.
/// Loopback, link-local, unique local, multicast and NAT64 (64:ff9b::/96) are outside 2000::/3.
fn v6_public(a: Ipv6Addr) -> bool {
    let s = a.segments();
    let embedded_v4 = || Ipv4Addr::from((u32::from(s[1]) << 16) | u32::from(s[2]));
    (s[0] & 0xe000) == 0x2000 && (s[0] != 0x2002 || v4_public(embedded_v4()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_parsing() {
        assert_eq!(
            parse_url("http://example.com/50MB.zip").unwrap(),
            Url { host: "example.com".into(), port: 80, path: "/50MB.zip".into() }
        );
        assert_eq!(parse_url("http://1.2.3.4:8080?x=1#frag").unwrap(), Url { host: "1.2.3.4".into(), port: 8080, path: "/?x=1".into() });
        let v6 = parse_url("http://[::1]:81/a").unwrap();
        assert_eq!(v6.host, "::1");
        assert_eq!(v6.host_header(), "[::1]:81");
        assert_eq!(parse_url("https://x/").unwrap_err(), "https_unsupported");
        for bad in ["ftp://x", "http://", "http://:80/", "http://h:x/", "http://u@h/", "http://h/a b", "http://h:0/"] {
            assert!(parse_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn redirects_resolve() {
        let base = parse_url("http://h:81/dir/file?q").unwrap();
        assert_eq!(resolve_location(&base, "http://o/x").unwrap(), "http://o/x");
        assert_eq!(resolve_location(&base, "/abs").unwrap(), "http://h:81/abs");
        assert_eq!(resolve_location(&base, "rel").unwrap(), "http://h:81/dir/rel");
        assert_eq!(resolve_location(&base, "//cdn/y").unwrap(), "http://cdn/y");
        assert_eq!(resolve_location(&base, "https://s/").unwrap_err(), "redirect_to_https");
        assert!(resolve_location(&base, "ftp://s/").is_err());
    }

    /// Should 3: the scope of the resolved address of a redirect hop.
    #[test]
    fn a_redirect_goes_only_to_a_global_address() {
        let rows: &[(&str, bool)] = &[
            ("192.168.1.1", false),
            ("10.0.0.1", false),
            ("172.16.0.1", false),
            ("127.0.0.1", false),
            ("169.254.1.1", false),
            ("100.64.0.1", false),
            ("0.0.0.0", false),
            ("224.0.0.1", false),
            ("255.255.255.255", false),
            ("::1", false),
            ("::", false),
            ("fe80::1", false),
            ("fd00::1", false),
            ("ff02::1", false),
            ("::ffff:192.168.1.1", false),
            ("::ffff:8.8.8.8", true),
            ("64:ff9b::a00:1", false),
            ("2002:c0a8:101::1", false),
            ("2002:808:808::1", true),
            ("8.8.8.8", true),
            ("1.1.1.1", true),
            ("2606:4700::1111", true),
        ];
        for (text, want) in rows {
            assert_eq!(public_target(text.parse().unwrap()), *want, "{text}");
        }
    }
}
