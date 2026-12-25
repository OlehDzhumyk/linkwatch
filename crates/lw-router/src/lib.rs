//! Optional read-only router telemetry over UPnP IGDv1/IGDv2 (unauthenticated LAN status & counters).
//!
//! Zero external crates or subprocesses: uses a tiny bounded SSDP M-SEARCH + HTTP/1.1 + SOAP XML
//! client with explicit timeouts on every socket call and no `unsafe` code.

pub mod advice;
#[cfg(feature = "router-audit")]
pub mod audit;
mod counter_reset; // task 0667
#[cfg(feature = "cve")]
pub mod cve;
mod igd_poll;
mod limits;
mod poll_time; // task 0824
mod soap; // task 0687
mod ssdp;
pub mod types;
pub mod vuln;
mod wan_facts; // task 0687
mod wan_rates; // task 0824

pub use ssdp::ssdp_location;
pub use types::{CveLookupResponse, PortCheck, RouterAudit};
pub use wan_facts::{OutsideAddr, PauseRead};

use anyhow::{Context, bail};
use counter_reset::ResetWatch;
use igd_poll::{Clock, poll_endpoints};
use lw_config::Router as RouterConfig;
use lw_config::{HttpUrl, parse_http_url};
use lw_model::{NoFactCause, RouterSample};
use poll_time::{Now, PollTime};
use ssdp::discover_igd_meta;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const HTTP_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_HTTP_BYTES: usize = 128 * 1024;
const MAX_HEADER_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgdEndpoints {
    pub base: HttpUrl,
    pub model: Option<String>,
    /// A person can set it, so it is never a model (task 0579).
    pub friendly_name: Option<String>,
    pub manufacturer: Option<String>,
    pub model_number: Option<String>,
    pub presentation_url: Option<String>,
    pub wan_common: Option<(String, String)>,
    pub wan_conn: Option<(String, String)>,
    /// The service `WANIPv6FirewallControl` (task 0687).
    pub ipv6_firewall: Option<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct UpnpMeta {
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub friendly_name: Option<String>,
    pub firmware_hint: Option<String>,
    pub admin_url: Option<String>,
    pub uptime_s: Option<u64>,
    pub wan_status: Option<String>,
    pub wan_access: Option<String>,
    pub link_down_mbps: Option<f64>,
    pub link_up_mbps: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CounterDelta {
    Rate(f64),
    Saturated,
    Reset,
}

/// The router answered, and the answer is not one of a UPnP gateway. The other errors of [`Poller::poll`]
/// mean that it did not answer (or that the host refused the request: an I/O error is then in the chain). The text is the message of the error.
#[derive(Debug)]
pub struct BadAnswer(pub String);

impl std::fmt::Display for BadAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BadAnswer {}

pub struct Poller {
    endpoints: Option<IgdEndpoints>,
    prev: Option<wan_rates::Before>,
    resets: ResetWatch,
    /// The time of now; a test gives its own.
    clock: Box<Clock>,
    fail_streak: u32,
    facts: wan_facts::FactsReader,
}

impl Default for Poller {
    fn default() -> Self {
        Self::new()
    }
}

impl Poller {
    pub fn new() -> Self {
        let started = Instant::now();
        Self::with_clock(move || Now::read(started))
    }

    fn with_clock(clock: impl Fn() -> Now + Send + Sync + 'static) -> Self {
        Self {
            endpoints: None,
            prev: None,
            resets: ResetWatch::default(),
            clock: Box::new(clock),
            fail_streak: 0,
            facts: Default::default(),
        }
    }

    /// Reads what the router says next to its counters, in the pause of the length `pause` after a poll that gave a
    /// sample. It ends before the pause does. After a failed poll do not call it: the router has a problem.
    pub async fn read_in_pause(&mut self, pause: Duration) -> PauseRead {
        match &self.endpoints {
            Some(eps) => self.facts.read(eps, &*self.clock, pause).await,
            None => PauseRead::default(),
        }
    }

    /// Discovers IGD endpoints if needed and polls read-only UPnP status & counters.
    pub async fn poll(&mut self, gateway: Ipv4Addr, cfg: &RouterConfig) -> anyhow::Result<RouterSample> {
        if self.endpoints.is_none() {
            let (desc_url, restart_number) = match &cfg.upnp_url {
                Some(u) => (parse_http_url(u)?, Err(NoFactCause::NotAsked)),
                None => {
                    let found = discover_igd_meta(gateway, Duration::from_millis(2400)).await?;
                    (parse_http_url(&found.location)?, found.restart_number)
                }
            };
            let xml = http_get(&desc_url, HTTP_TIMEOUT).await?;
            let eps = parse_igd_xml(&xml, &desc_url);
            if eps.wan_common.is_none() && eps.wan_conn.is_none() {
                bail!(BadAnswer("router IGD XML contained neither WANCommonInterfaceConfig nor WANIP/PPPConnection".into()));
            }
            self.facts.found(&eps.base.host, restart_number);
            self.endpoints = Some(eps);
        }

        let Some(eps) = self.endpoints.clone() else {
            bail!("missing IGD endpoints");
        };

        let start = (self.clock)();
        let res = poll_endpoints(&eps, &*self.clock).await;
        match res {
            Ok((mut sample, readings)) => {
                self.fail_streak = 0;
                let totals = readings.map(|r| r.total.ok());
                let time = PollTime { start, end: (self.clock)() };
                sample.counter_reset = self.resets.note(&eps.base.host, totals, time);
                wan_rates::note(&mut self.prev, eps.base.base_string(), readings, self.resets.doubts(), &mut sample);
                Ok(sample)
            }
            Err(e) => {
                self.fail_streak += 1;
                if self.fail_streak >= 3 {
                    self.endpoints = None;
                    // Nobody knows if the next answers are of the same router: no rate over this.
                    self.prev.iter_mut().for_each(|before| before.lost = true);
                }
                Err(e)
            }
        }
    }
}

/// The value where a 32-bit counter stops, on a router that does not start again at 0.
fn is_clamped(total: u64) -> bool {
    total == i32::MAX as u64 || total == u32::MAX as u64
}

/// Computes per-second rate between two cumulative counters, handling 32-bit wraparound and
/// routers (observed on DOCSIS CPEs) whose signed/unsigned 32-bit byte counters clamp at MAX.
pub fn counter_delta(prev: u64, cur: u64, dt_s: f64, max_rate: f64) -> CounterDelta {
    if dt_s <= 0.0 || !dt_s.is_finite() {
        return CounterDelta::Reset;
    }
    if cur == prev && is_clamped(cur) {
        return CounterDelta::Saturated;
    }
    let delta = if cur >= prev {
        cur - prev
    } else if prev <= u32::MAX as u64 && cur <= u32::MAX as u64 {
        (u32::MAX as u64 - prev) + cur + 1
    } else {
        return CounterDelta::Reset;
    };
    let rate = delta as f64 / dt_s;
    if rate.is_finite() && rate <= max_rate { CounterDelta::Rate(rate) } else { CounterDelta::Reset }
}

/// Probes UPnP IGD metadata once (vendor, model, SSDP Server hint, admin URL, link stats).
pub async fn probe_upnp_meta(gateway: Ipv4Addr, upnp_url: Option<&str>) -> anyhow::Result<UpnpMeta> {
    let (desc_url, server) = match upnp_url {
        Some(u) => (parse_http_url(u)?, None),
        None => {
            let found = discover_igd_meta(gateway, Duration::from_millis(2000)).await?;
            (parse_http_url(&found.location)?, found.server)
        }
    };
    let xml = http_get(&desc_url, HTTP_TIMEOUT).await?;
    let eps = parse_igd_xml(&xml, &desc_url);
    let mut meta = UpnpMeta {
        vendor: eps.manufacturer.clone(),
        model: eps.model.clone().or_else(|| eps.model_number.clone()),
        friendly_name: eps.friendly_name.clone(),
        firmware_hint: server,
        admin_url: eps.presentation_url.clone(),
        ..Default::default()
    };
    let started = Instant::now();
    if (eps.wan_common.is_some() || eps.wan_conn.is_some())
        && let Ok((s, _)) = poll_endpoints(&eps, &move || Now::read(started)).await
    {
        meta.uptime_s = s.uptime_s;
        meta.wan_status = s.wan_status;
        meta.wan_access = s.wan_access;
        meta.link_down_mbps = s.link_down_mbps;
        meta.link_up_mbps = s.link_up_mbps;
    }
    Ok(meta)
}

async fn http_get(url: &HttpUrl, timeout: Duration) -> anyhow::Result<String> {
    let req = format!("GET {} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\nUser-Agent: linkwatch\r\n\r\n", url.path, url.host, url.port);
    http_exchange(url, req.as_bytes(), timeout).await
}

async fn http_exchange(target: &HttpUrl, req: &[u8], timeout: Duration) -> anyhow::Result<String> {
    let (code, _, body) = http_exchange_raw(target, req, timeout).await?;
    // The code only: the text of the router can hold its outside address, and an error goes to the log.
    anyhow::ensure!((200..300).contains(&code), BadAnswer(format!("HTTP {code}")));
    Ok(body)
}

pub(crate) async fn http_exchange_raw(target: &HttpUrl, req: &[u8], timeout: Duration) -> anyhow::Result<(u16, String, String)> {
    let mut buf = Vec::with_capacity(4096);
    let read = tokio::time::timeout(timeout, http_read(target, req, &mut buf)).await;
    match read.unwrap_or_else(|_| Err(anyhow::anyhow!("HTTP timeout to {}:{}", target.host, target.port))) {
        Ok(()) if buf.is_empty() => bail!("no HTTP answer from {}:{}", target.host, target.port),
        Ok(()) => parse_http_raw(&buf),
        Err(e) if buf.is_empty() || e.is::<BadAnswer>() => Err(e),
        // A part of an answer came: the router is not silent.
        Err(e) => Err(e.context(BadAnswer("HTTP answer cut off".into()))),
    }
}

/// Sends `req` and reads into `buf` until the end of the answer.
async fn http_read(target: &HttpUrl, req: &[u8], buf: &mut Vec<u8>) -> anyhow::Result<()> {
    let mut s = TcpStream::connect((target.host.as_str(), target.port))
        .await
        .with_context(|| format!("connect {}:{}", target.host, target.port))?;
    s.write_all(req).await.context("send HTTP request")?;
    let mut chunk = [0u8; 4096];
    loop {
        let n = s.read(&mut chunk).await.context("read HTTP response")?;
        if n == 0 {
            return Ok(());
        }
        if buf.len() + n > MAX_HTTP_BYTES {
            // A cut-off XML/SOAP body would parse into wrong or missing values: refuse it.
            bail!(BadAnswer(format!("HTTP response from {}:{} larger than {MAX_HTTP_BYTES} bytes", target.host, target.port)));
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

pub fn parse_http_raw(raw: &[u8]) -> anyhow::Result<(u16, String, String)> {
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .filter(|&p| p <= MAX_HEADER_BYTES)
        .ok_or_else(|| BadAnswer("malformed HTTP response".into()))?;
    let head = String::from_utf8_lossy(&raw[..sep]).into_owned();
    let status_line = head.lines().next().unwrap_or_default();
    let code: u16 = status_line.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    let chunked = head.lines().any(|l| {
        l.split_once(':')
            .is_some_and(|(k, v)| k.trim().eq_ignore_ascii_case("transfer-encoding") && v.to_ascii_lowercase().contains("chunked"))
    });
    let body = &raw[sep + 4..];
    let decoded = if chunked { decode_chunked(body).ok_or_else(|| BadAnswer("invalid chunked HTTP body".into()))? } else { body.to_vec() };
    Ok((code, head, String::from_utf8_lossy(&decoded).into_owned()))
}

pub fn decode_chunked(mut src: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    while !src.is_empty() {
        let crlf = src.windows(2).position(|w| w == b"\r\n")?;
        let line = std::str::from_utf8(&src[..crlf]).ok()?.trim();
        let hex_len = line.split(';').next()?.trim();
        let size = usize::from_str_radix(hex_len, 16).ok()?;
        src = &src[crlf + 2..];
        if size == 0 {
            return Some(out);
        }
        if src.len() < size {
            return None;
        }
        out.extend_from_slice(&src[..size]);
        src = &src[size..];
        if src.starts_with(b"\r\n") {
            src = &src[2..];
        }
    }
    Some(out)
}

/// Extracts IGD model info and WANCommonInterfaceConfig / WAN*Connection control URLs.
pub fn parse_igd_xml(xml: &str, base: &HttpUrl) -> IgdEndpoints {
    let root_header = match find_ascii_ci(xml, "<deviceList>") {
        Some(pos) => &xml[..pos],
        None => xml,
    };
    let mfg = xml_tag_text(root_header, "manufacturer");
    let model_name = xml_tag_text(root_header, "modelName");
    let friendly_name = xml_tag_text(root_header, "friendlyName");
    let model_number = xml_tag_text(root_header, "modelNumber");
    let presentation_url = xml_tag_text(root_header, "presentationURL");
    let model = match (&mfg, &model_name) {
        (Some(a), Some(b)) if !b.to_ascii_lowercase().contains(&a.to_ascii_lowercase()) => Some(format!("{a} {b}")),
        (_, Some(b)) => Some(b.clone()),
        (Some(a), None) => Some(a.clone()),
        (None, None) => None,
    };

    let mut wan_common = None;
    let mut wan_conn = None;
    let mut ipv6_firewall = None;
    for svc in xml_blocks(xml, "service") {
        let Some(stype) = xml_tag_text(svc, "serviceType") else {
            continue;
        };
        let Some(ctrl) = xml_tag_text(svc, "controlURL") else {
            continue;
        };
        if !has_only(&stype, SERVICE_TYPE_SIGNS) || !has_only(&ctrl, CONTROL_URL_SIGNS) {
            continue;
        }
        if wan_common.is_none() && stype.contains(":service:WANCommonInterfaceConfig:") {
            wan_common = Some((stype, ctrl));
        } else if wan_conn.is_none() && (stype.contains(":service:WANIPConnection:") || stype.contains(":service:WANPPPConnection:")) {
            wan_conn = Some((stype, ctrl));
        } else if ipv6_firewall.is_none() && stype.contains(":service:WANIPv6FirewallControl:") {
            ipv6_firewall = Some((stype, ctrl));
        }
    }

    IgdEndpoints {
        base: base.clone(),
        model,
        friendly_name,
        manufacturer: mfg,
        model_number,
        presentation_url,
        wan_common,
        wan_conn,
        ipv6_firewall,
    }
}

/// The signs of a service type next to ASCII letters and digits: `urn:schemas-upnp-org:service:WANIPConnection:1`.
const SERVICE_TYPE_SIGNS: &str = ":-._";
/// The signs of a control address next to ASCII letters and digits: those of a URL with a path and a query.
const CONTROL_URL_SIGNS: &str = "/:-._~?&=%+;,@!$*()";

/// Both texts go into a request as they are, so only the characters that they need are good.
fn has_only(text: &str, signs: &str) -> bool {
    text.chars().all(|c| c.is_ascii_alphanumeric() || signs.contains(c))
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    (0..=h.len() - n.len()).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

fn xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(rel_start) = find_ascii_ci(&xml[pos..], &open) {
        let abs_start = pos + rel_start;
        let after_open = abs_start + open.len();
        let Some(next_ch) = xml[after_open..].chars().next() else {
            break;
        };
        if next_ch != '>' && !next_ch.is_ascii_whitespace() {
            pos = after_open;
            continue;
        }
        let Some(rel_gt) = xml[after_open..].find('>') else {
            break;
        };
        let content_start = after_open + rel_gt + 1;
        let Some(rel_end) = find_ascii_ci(&xml[content_start..], &close) else {
            break;
        };
        let content_end = content_start + rel_end;
        out.push(&xml[content_start..content_end]);
        pos = content_end + close.len();
    }
    out
}

/// Extracts inner trimmed text of the first `<tag>...</tag>` (case-insensitive, non-nested).
pub fn xml_tag_text(xml: &str, tag: &str) -> Option<String> {
    xml_blocks(xml, tag).into_iter().next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests;
