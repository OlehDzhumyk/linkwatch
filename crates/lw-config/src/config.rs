//! Configuration (TOML). Every field has a default so an empty file works.

use lw_model::IfaceRole;
pub use lw_model::{Classify, Storage};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::path::{Path, PathBuf};

// Task 0228.
pub use lw_model::Ipv6Mode;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Measurement profile: "light" (5 s, for small boards), "standard" (1 s), "detailed" (0.5 s,
    /// Wi-Fi statistics every second). Values set explicitly in [intervals] override the profile.
    pub profile: Profile,
    /// Root for all sessions. Each `run` creates <data_dir>/<session>/.
    pub data_dir: PathBuf,
    pub interfaces: Vec<IfaceConfig>,
    pub targets: Targets,
    pub intervals: Intervals,
    pub classify: Classify,
    pub speed: Speed,
    pub web: Web,
    pub site: SiteRef,
    pub storage: Storage,
    pub router: Router,
    pub alerts: Alerts,
    pub advisor: Advisor,
    /// Evidence level (task 0431): what the run may read beyond the measurement. Not the profile.
    #[serde(default)]
    pub evidence: crate::evidence::Evidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Light,
    #[default]
    Standard,
    Detailed,
}

impl Profile {
    pub fn intervals(self) -> Intervals {
        let d = Intervals::default();
        match self {
            Profile::Standard => d,
            Profile::Light => Intervals {
                probe_ms: 5000,
                probe_timeout_ms: 2000,
                dns_s: 30,
                tcp_s: 30,
                wifi_s: 30,
                survey_s: 30,
                scan_s: 1800,
                host_s: 30,
                ..d
            },
            Profile::Detailed => {
                Intervals { probe_ms: 500, probe_timeout_ms: 450, dns_s: 5, tcp_s: 2, wifi_s: 1, survey_s: 2, scan_s: 600, host_s: 5, ..d }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IfaceConfig {
    pub name: String,
    /// Detected from sysfs when omitted.
    #[serde(default)]
    pub role: Option<IfaceRole>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Targets {
    /// Router. None = take the default gateway of each interface.
    pub gateway: Option<IpAddr>,
    /// First hop inside the ISP. "auto" discovery when None and `isp_hop_auto`.
    pub isp_hop: Option<IpAddr>,
    pub isp_hop_auto: bool,
    /// ICMP targets on the internet. Internet is "down" only when ALL fail.
    pub internet: Vec<IpAddr>,
    /// TCP connect targets (ICMP may be filtered or rate-limited).
    pub tcp: Vec<SocketAddr>,
    /// The public DNS servers (class `public`, task 0224). Empty = [`DEFAULT_PUBLIC_DNS`]. The
    /// router (the gateway, when it answers on port 53) and the provider servers (the lease, or
    /// the upstream of /etc/resolv.conf without the 127.0.0.53 stub) are asked as well, in turn:
    /// one query per DNS slot ([`Targets::public_dns`]).
    pub dns_servers: Vec<IpAddr>,
    pub dns_name: String,
    /// IPv6 probes (task 0228, ADR 0012): "auto" probes IPv6 on a path that has a usable global
    /// IPv6 address; "off" sends no IPv6 packet. Collect only: no verdict reads the results.
    pub ipv6: Ipv6Mode,
    /// IPv6 ICMP targets on the internet (task 0462, ADR 0012): literal native addresses, never
    /// names, so a DNS64 answer cannot send a probe to a NAT64 prefix (the check refuses one).
    pub internet6: Vec<Ipv6Addr>,
    /// TCP connect targets over IPv6 (`"[address]:port"`), with the rules of `internet6`.
    pub tcp6: Vec<SocketAddrV6>,
    /// STUN servers (`"address:port"`, IPv4 only; task 0225): the public address of each path as a
    /// salted hash, every 5 min. A third party gets one small UDP packet. Empty (default) = off.
    pub stun: Vec<SocketAddr>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Intervals {
    pub probe_ms: u64,
    pub probe_timeout_ms: u64,
    pub dns_s: u64,
    /// TCP connect probes (every N seconds; they open real connections).
    pub tcp_s: u64,
    pub wifi_s: u64,
    pub survey_s: u64,
    /// Active scan of neighbouring networks. 0 = off. Needs CAP_NET_ADMIN to trigger;
    /// without it only cached results are read.
    pub scan_s: u64,
    /// Seconds between heartbeat records (1..=60). The systemd watchdog has its own 5 s feed.
    pub heartbeat_s: u64,
    pub isp_rediscover_s: u64,
    /// Host health sampling interval in seconds (0 = off).
    pub host_s: u64,
    /// Active LAN device count interval in seconds (0 = off; minimum 60 when enabled).
    pub lan_s: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Speed {
    pub enabled: bool,
    /// Plain http:// URLs of large files. Tried in order until one works.
    pub urls: Vec<String>,
    /// Upper bound of bytes per test.
    pub max_bytes: u64,
    /// Whole request limit (DNS, connect, headers, body).
    pub timeout_s: u64,
    /// Measure the body for this long, then stop (time-based test).
    pub duration_s: u64,
    /// The first part of the body is TCP warm-up (slow start) and is not counted.
    pub warmup_ms: u64,
    pub interval_min: u64,
    /// Peak window (local time, "HH:MM"), uses `peak_interval_min`. End may be before start (wraps midnight).
    pub peak_start: String,
    pub peak_end: String,
    pub peak_interval_min: u64,
    /// Delay of the first test after start.
    pub first_after_s: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    pub enabled: bool,
    /// Address of the UI. Absent: chosen by [`Web::resolve`] (the home network with a token
    /// file, else loopback). Set: used as it is.
    pub listen: Option<SocketAddr>,
    /// Optional access token. When set, every request needs `?token=<token>` once (it is
    /// then kept in a cookie) or `Authorization: Bearer <token>`. Use it when listening on the LAN.
    pub token: Option<String>,
    /// Who may read the UI and the GET API when a token is set: `token` (default, only
    /// token holders) or `open` (anyone on the network may view; changes still need the token).
    pub view: ViewAccess,
}

/// Read access to the web UI when `[web] token` is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ViewAccess {
    #[default]
    Token,
    Open,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct SiteRef {
    /// Path to a site layout TOML (see site.rs). Optional.
    pub file: Option<PathBuf>,
    /// Observation point for this session, e.g. "B1/F2/R3".
    pub point: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Router {
    /// Poll optional read-only router telemetry (disabled by default).
    pub enabled: bool,
    /// Use unauthenticated UPnP IGD SOAP queries against the default gateway.
    pub upnp: bool,
    /// Optional explicit IGD XML URL, e.g. "http://192.168.0.1:49152/IGDdevicedesc.xml".
    /// When omitted, SSDP discovery on the gateway is used.
    pub upnp_url: Option<String>,
    /// Polling interval in seconds.
    pub interval_s: u64,
    /// Optional NIST NVD API key for higher rate limits on manual CVE lookups.
    pub nvd_api_key: Option<String>,
}

impl Default for Router {
    fn default() -> Self {
        Self { enabled: false, upnp: true, upnp_url: None, interval_s: 15, nvd_api_key: None }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Alerts {
    /// Send ntfy alerts on sustained outages and security events.
    pub enabled: bool,
    /// HTTP/HTTPS URL of an ntfy topic (e.g. "https://ntfy.example.com/linkwatch"). The key keeps
    /// the old name `webhook_url`; the request is plain text for ntfy, not JSON.
    pub webhook_url: Option<String>,
    /// Optional Bearer token for Authorization header.
    pub bearer_token: Option<String>,
    /// Seconds an outage verdict must persist before firing an alert.
    pub min_outage_s: u64,
    /// Emit immediate alerts on passive security detector events.
    pub security_events: bool,
    /// Minimum seconds between repeated alerts with the same key.
    pub cooldown_s: u64,
    /// Language of the outage alert text (task 0420). Default English.
    pub lang: AlertLang,
    /// The opt-in statistics digest by ntfy (task 0429). Default `off`.
    pub digest: AlertDigest,
}

/// Readiness advisor (docs/ADVISOR.md).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Advisor {
    /// Risk codes the user accepts. An accepted risk is never reported (`linkwatch check`, run events).
    /// Blocking items cannot be accepted. Codes: see `RULES` (config/risks.rs).
    pub accept: Vec<String>,
}

impl Default for Alerts {
    fn default() -> Self {
        Self {
            enabled: false,
            webhook_url: None,
            bearer_token: None,
            min_outage_s: 60,
            security_events: true,
            cooldown_s: 300,
            lang: AlertLang::En,
            digest: AlertDigest::Off,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            profile: Profile::Standard,
            data_dir: PathBuf::from("/var/lib/linkwatch"),
            interfaces: vec![],
            targets: Targets::default(),
            intervals: Intervals::default(),
            classify: Classify::default(),
            speed: Speed::default(),
            web: Web::default(),
            site: SiteRef::default(),
            storage: Storage::default(),
            router: Router::default(),
            alerts: Alerts::default(),
            advisor: Advisor::default(),
            evidence: crate::evidence::Evidence::default(),
        }
    }
}

/// The public DNS servers when `[targets] dns_servers` is empty (task 0224): two operators, so
/// one public outage does not look like "every class fails". Both answer on port 53 without a
/// key, and the internet targets already ping them.
pub const DEFAULT_PUBLIC_DNS: [IpAddr; 2] = [IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9))];

/// The IPv6 internet targets by default: the IPv6 addresses of the operators of the IPv4 defaults
/// (Cloudflare, Google, Quad9), so both families ask the same networks.
pub const DEFAULT_INTERNET6: [Ipv6Addr; 3] = [
    Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111),
    Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888),
    Ipv6Addr::new(0x2620, 0xfe, 0, 0, 0, 0, 0, 0xfe),
];

impl Targets {
    /// The servers of the `public` DNS class: `dns_servers`, else [`DEFAULT_PUBLIC_DNS`].
    pub fn public_dns(&self) -> Vec<IpAddr> {
        if self.dns_servers.is_empty() { DEFAULT_PUBLIC_DNS.to_vec() } else { self.dns_servers.clone() }
    }
}

impl Default for Targets {
    fn default() -> Self {
        Self {
            gateway: None,
            isp_hop: None,
            isp_hop_auto: true,
            internet: [[1, 1, 1, 1], [8, 8, 8, 8], [9, 9, 9, 9]].map(IpAddr::from).to_vec(),
            tcp: vec![SocketAddr::from(([1, 1, 1, 1], 443)), SocketAddr::from(([8, 8, 8, 8], 443))],
            dns_servers: vec![],
            dns_name: "example.com".into(),
            ipv6: Ipv6Mode::Auto,
            internet6: DEFAULT_INTERNET6.to_vec(),
            tcp6: DEFAULT_INTERNET6[..2].iter().map(|ip| SocketAddrV6::new(*ip, 443, 0, 0)).collect(),
            stun: vec![],
        }
    }
}

impl Default for Intervals {
    fn default() -> Self {
        Self {
            probe_ms: 1000,
            probe_timeout_ms: 900,
            dns_s: 10,
            tcp_s: 5,
            wifi_s: 10,
            survey_s: 10,
            scan_s: 900,
            heartbeat_s: 10,
            isp_rediscover_s: 600,
            host_s: 10,
            lan_s: 0,
        }
    }
}

impl Default for Speed {
    fn default() -> Self {
        Self {
            enabled: true,
            // The operator of the second one (Scaleway) offers it on http://ping.online.net/:
            // "Download test files from this server" (read 2026-12-22, task 0634).
            urls: vec!["http://ipv4.download.thinkbroadband.com/1GB.zip".into(), "http://ping.online.net/1000Mo.dat".into()],
            // Stops the download at 50 MiB; slower links stop at `duration_s` first.
            max_bytes: 50 * 1024 * 1024,
            timeout_s: 30,
            duration_s: 8,
            warmup_ms: 1500,
            // 4 tests per day. At most 4 x 50 MiB = 200 MiB per day per interface.
            interval_min: 360,
            // The evening peak window is kept, but it is not faster by default.
            peak_start: "18:00".into(),
            peak_end: "00:00".into(),
            peak_interval_min: 360,
            first_after_s: 60,
        }
    }
}

impl Default for Web {
    fn default() -> Self {
        // The listen address comes from `Web::resolve`: local only unless a token file exists.
        Self { enabled: true, listen: None, token: None, view: ViewAccess::Token }
    }
}

pub(crate) mod errors;
mod http_url;
mod risks;
mod v6_targets;
mod validate;
mod web_plan;

pub use http_url::{HttpUrl, parse_http_url};
pub use risks::RULES;
pub use web_plan::{LAN_LISTEN, LOCAL_LISTEN, TokenSource, WebPlan};

impl Config {
    pub fn load(path: Option<&Path>) -> anyhow::Result<Self> {
        let cfg: Config = match path {
            Some(p) => {
                let text = std::fs::read_to_string(p).map_err(|e| anyhow::anyhow!("cannot read config {}: {e}", p.display()))?;
                errors::load(&text).map_err(|e| anyhow::anyhow!("invalid config {}: {e}", p.display()))?
            }
            None => Config::default(),
        };
        Ok(cfg)
    }

    /// Parse TOML, applying the profile's intervals underneath explicit [intervals] values. An
    /// error has the line, a known key and a fixed text (`errors`).
    pub fn from_toml(text: &str) -> anyhow::Result<Self> {
        let mut user: toml::Table = text.parse().map_err(|e| errors::syntax(text, &e))?;
        let profile: Profile = match user.get("profile") {
            Some(v) => v.clone().try_into().map_err(|e| errors::typed(text, &e, Some("profile")))?,
            None => Profile::Standard,
        };
        let mut merged = toml::Table::try_from(profile.intervals())?;
        if let Some(toml::Value::Table(t)) = user.remove("intervals") {
            for (k, v) in t {
                merged.insert(k, v);
            }
        }
        user.insert("intervals".into(), toml::Value::Table(merged));
        let mut cfg: Config = toml::Value::Table(user).try_into().map_err(|e| errors::typed(text, &e, None))?;
        if cfg.classify.debounce.is_some() || cfg.classify.window.is_some() {
            tracing::warn!("config: classify.debounce and classify.window (ticks) are deprecated; use debounce_s and window_s (seconds)");
        }
        cfg.classify.resolve(cfg.intervals.probe_ms);
        Ok(cfg)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookTarget {
    pub https: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

/// Validates and parses an `http://` or `https://` webhook URL. It lives here, not in `notify`, so
/// that a config is valid in every build, also in one without the `alerts` feature.
pub fn parse_webhook_url(raw: &str) -> anyhow::Result<WebhookTarget> {
    let trimmed = raw.trim();
    let (https, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else {
        anyhow::bail!("webhook_url must start with http:// or https://");
    };
    anyhow::ensure!(
        !rest.bytes().any(|b| b.is_ascii_control() || b == b' '),
        "webhook_url contains invalid whitespace or control characters"
    );
    let (auth, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    anyhow::ensure!(!auth.is_empty() && !auth.contains('@'), "invalid host in webhook_url");
    let default_port = if https { 443 } else { 80 };
    let (host, port) = if let Some(v6) = auth.strip_prefix('[') {
        let (h, p_part) = v6.split_once(']').ok_or_else(|| anyhow::anyhow!("invalid IPv6 host"))?;
        anyhow::ensure!(!h.is_empty(), "empty host in webhook_url");
        if p_part.is_empty() {
            (h.to_string(), default_port)
        } else {
            let p_str = p_part.strip_prefix(':').ok_or_else(|| anyhow::anyhow!("invalid port in webhook_url"))?;
            let port: u16 = p_str.parse().map_err(|_| anyhow::anyhow!("invalid port in webhook_url"))?;
            (h.to_string(), port)
        }
    } else if let Some((h, p_str)) = auth.rsplit_once(':') {
        anyhow::ensure!(!h.is_empty() && !h.contains(':'), "invalid host:port in webhook_url");
        let port: u16 = p_str.parse().map_err(|_| anyhow::anyhow!("invalid port in webhook_url"))?;
        (h.to_string(), port)
    } else {
        (auth.to_string(), default_port)
    };
    Ok(WebhookTarget { https, host, port, path: path.to_string() })
}

pub fn parse_hhmm(s: &str) -> anyhow::Result<(u32, u32)> {
    let (h, m) = s.split_once(':').ok_or_else(|| anyhow::anyhow!("the time must be HH:MM"))?;
    let number = |t: &str| t.parse::<u32>().map_err(|_| anyhow::anyhow!("the time must be HH:MM"));
    let (h, m) = (number(h)?, number(m)?);
    anyhow::ensure!(h < 24 && m < 60, "the time must be from 00:00 to 23:59");
    Ok((h, m))
}

#[cfg(test)]
mod tests;

/// Language of the outage alert text (`[alerts] lang`, task 0420).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AlertLang {
    #[default]
    En,
    Uk,
}

/// The statistics digest (`[alerts] digest`, task 0429; docs/design/canary-mark-and-stats.md §2.3):
/// one short ntfy message per week or month. Off by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AlertDigest {
    #[default]
    Off,
    Weekly,
    Monthly,
}
