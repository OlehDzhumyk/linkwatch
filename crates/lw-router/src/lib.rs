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
mod ssdp;
pub mod types;
pub mod vuln;

pub use ssdp::{discover_igd, ssdp_location};
pub use types::{CveLookupResponse, PortCheck, RouterAudit};

use anyhow::{Context, bail};
use counter_reset::{At, ResetWatch};
use lw_config::Router as RouterConfig;
use lw_config::{HttpUrl, parse_http_url};
use lw_model::RouterSample;
use ssdp::discover_igd_meta;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant, SystemTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const HTTP_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_HTTP_BYTES: usize = 128 * 1024;
const MAX_HEADER_BYTES: usize = 16 * 1024;
/// 10 Gbit/s: no home connection is faster.
const MAX_BYTE_RATE: f64 = 10_000_000_000.0 / 8.0;
const MAX_PKT_RATE: f64 = 2_000_000.0;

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

#[derive(Debug, Clone)]
struct PrevCounters {
    base: String,
    at: Instant,
    rx_bytes: Option<u64>,
    tx_bytes: Option<u64>,
    rx_pkts: Option<u64>,
    tx_pkts: Option<u64>,
}

/// The router answered, and the answer is not one of a UPnP gateway. The other errors of [`Poller::poll`]
/// mean that it did not answer. The text is the message of the error.
#[derive(Debug)]
pub struct BadAnswer(String);

impl std::fmt::Display for BadAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BadAnswer {}

pub struct Poller {
    endpoints: Option<IgdEndpoints>,
    prev: Option<PrevCounters>,
    resets: ResetWatch,
    /// The start of the monotonic time of `resets`.
    started: Instant,
    fail_streak: u32,
}

impl Default for Poller {
    fn default() -> Self {
        Self::new()
    }
}

impl Poller {
    pub fn new() -> Self {
        Self { endpoints: None, prev: None, resets: ResetWatch::default(), started: Instant::now(), fail_streak: 0 }
    }

    /// Discovers IGD endpoints if needed and polls read-only UPnP status & counters.
    pub async fn poll(&mut self, gateway: Ipv4Addr, cfg: &RouterConfig) -> anyhow::Result<RouterSample> {
        if self.endpoints.is_none() {
            let desc_url = match &cfg.upnp_url {
                Some(u) => parse_http_url(u)?,
                None => {
                    let found = discover_igd(gateway, Duration::from_millis(2400)).await?;
                    parse_http_url(&found)?
                }
            };
            let xml = http_get(&desc_url, HTTP_TIMEOUT).await?;
            let eps = parse_igd_xml(&xml, &desc_url);
            if eps.wan_common.is_none() && eps.wan_conn.is_none() {
                bail!(BadAnswer("router IGD XML contained neither WANCommonInterfaceConfig nor WANIP/PPPConnection".into()));
            }
            self.endpoints = Some(eps);
        }

        let Some(eps) = self.endpoints.clone() else {
            bail!("missing IGD endpoints");
        };

        let res = poll_endpoints(&eps).await;
        match res {
            Ok((mut sample, rx_b, tx_b, rx_p, tx_p)) => {
                self.fail_streak = 0;
                let now = Instant::now();
                let wall = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
                let at = At { mono: now.duration_since(self.started), wall };
                sample.counter_reset = self.resets.note(&eps.base.host, [rx_b, tx_b, rx_p, tx_p], at);
                let base_key = eps.base.base_string();
                if let Some(prev) = &self.prev
                    && prev.base == base_key
                {
                    let dt = now.duration_since(prev.at).as_secs_f64();
                    if (1.0..=300.0).contains(&dt) {
                        if let (Some(p), Some(c)) = (prev.rx_bytes, rx_b) {
                            match counter_delta(p, c, dt, MAX_BYTE_RATE) {
                                CounterDelta::Rate(r) => sample.wan_rx_mbps = Some(r * 8.0 / 1e6),
                                CounterDelta::Saturated => sample.bytes_saturated = true,
                                CounterDelta::Reset => {}
                            }
                        }
                        if let (Some(p), Some(c)) = (prev.tx_bytes, tx_b) {
                            match counter_delta(p, c, dt, MAX_BYTE_RATE) {
                                CounterDelta::Rate(r) => sample.wan_tx_mbps = Some(r * 8.0 / 1e6),
                                CounterDelta::Saturated => sample.bytes_saturated = true,
                                CounterDelta::Reset => {}
                            }
                        }
                        if let (Some(p), Some(c)) = (prev.rx_pkts, rx_p)
                            && let CounterDelta::Rate(r) = counter_delta(p, c, dt, MAX_PKT_RATE)
                        {
                            sample.wan_rx_pps = Some(r);
                        }
                        if let (Some(p), Some(c)) = (prev.tx_pkts, tx_p)
                            && let CounterDelta::Rate(r) = counter_delta(p, c, dt, MAX_PKT_RATE)
                        {
                            sample.wan_tx_pps = Some(r);
                        }
                    }
                }
                self.prev = Some(PrevCounters { base: base_key, at: now, rx_bytes: rx_b, tx_bytes: tx_b, rx_pkts: rx_p, tx_pkts: tx_p });
                Ok(sample)
            }
            Err(e) => {
                self.fail_streak += 1;
                if self.fail_streak >= 3 {
                    self.endpoints = None;
                    self.prev = None;
                }
                Err(e)
            }
        }
    }
}

async fn poll_endpoints(eps: &IgdEndpoints) -> anyhow::Result<(RouterSample, Option<u64>, Option<u64>, Option<u64>, Option<u64>)> {
    let mut sample = RouterSample { source: Some("upnp_igd".into()), model: eps.model.clone(), ..Default::default() };
    let mut any_ok = false;
    let mut rx_b = None;
    let mut tx_b = None;
    let mut rx_p = None;
    let mut tx_p = None;

    if let Some((svc, ctrl)) = &eps.wan_common {
        if let Ok(xml) = soap_call(&eps.base, ctrl, svc, "GetCommonLinkProperties").await {
            any_ok = true;
            sample.wan_access = xml_tag_text(&xml, "NewWANAccessType");
            sample.phy_status = xml_tag_text(&xml, "NewPhysicalLinkStatus");
            sample.link_down_mbps = xml_tag_text(&xml, "NewLayer1DownstreamMaxBitRate")
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|&v| v > 0)
                .map(|v| v as f64 / 1e6);
            sample.link_up_mbps = xml_tag_text(&xml, "NewLayer1UpstreamMaxBitRate")
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|&v| v > 0)
                .map(|v| v as f64 / 1e6);
        }
        if let Ok(xml) = soap_call(&eps.base, ctrl, svc, "GetTotalBytesReceived").await
            && let Some(v) = xml_tag_text(&xml, "NewTotalBytesReceived").and_then(|s| s.parse::<u64>().ok())
        {
            any_ok = true;
            rx_b = Some(v);
        }
        if let Ok(xml) = soap_call(&eps.base, ctrl, svc, "GetTotalBytesSent").await
            && let Some(v) = xml_tag_text(&xml, "NewTotalBytesSent").and_then(|s| s.parse::<u64>().ok())
        {
            any_ok = true;
            tx_b = Some(v);
        }
        if let Ok(xml) = soap_call(&eps.base, ctrl, svc, "GetTotalPacketsReceived").await
            && let Some(v) = xml_tag_text(&xml, "NewTotalPacketsReceived").and_then(|s| s.parse::<u64>().ok())
        {
            any_ok = true;
            rx_p = Some(v);
        }
        if let Ok(xml) = soap_call(&eps.base, ctrl, svc, "GetTotalPacketsSent").await
            && let Some(v) = xml_tag_text(&xml, "NewTotalPacketsSent").and_then(|s| s.parse::<u64>().ok())
        {
            any_ok = true;
            tx_p = Some(v);
        }
    }

    if let Some((svc, ctrl)) = &eps.wan_conn
        && let Ok(xml) = soap_call(&eps.base, ctrl, svc, "GetStatusInfo").await
    {
        any_ok = true;
        sample.wan_status = xml_tag_text(&xml, "NewConnectionStatus");
        sample.last_error = xml_tag_text(&xml, "NewLastConnectionError").filter(|e| !e.eq_ignore_ascii_case("ERROR_NONE"));
        sample.uptime_s = xml_tag_text(&xml, "NewUptime").and_then(|s| s.parse::<u64>().ok());
    }

    anyhow::ensure!(any_ok, "no UPnP SOAP action succeeded on {}", eps.base.base_string());
    (sample.wan_rx_bytes, sample.wan_tx_bytes) = (rx_b, tx_b);
    Ok((sample, rx_b, tx_b, rx_p, tx_p))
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
            let (found, srv) = discover_igd_meta(gateway, Duration::from_millis(2000)).await?;
            (parse_http_url(&found)?, srv)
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
    if (eps.wan_common.is_some() || eps.wan_conn.is_some())
        && let Ok((s, _, _, _, _)) = poll_endpoints(&eps).await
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

async fn soap_call(base: &HttpUrl, control_path: &str, service_type: &str, action: &str) -> anyhow::Result<String> {
    let target = base.with_path(control_path);
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
<s:Body><u:{action} xmlns:u=\"{service_type}\"/></s:Body></s:Envelope>"
    );
    let req = format!(
        "POST {} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{service_type}#{action}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        target.path,
        target.host,
        target.port,
        body.len()
    );
    http_exchange(&target, req.as_bytes(), HTTP_TIMEOUT).await
}

async fn http_exchange(target: &HttpUrl, req: &[u8], timeout: Duration) -> anyhow::Result<String> {
    let (code, head, body) = http_exchange_raw(target, req, timeout).await?;
    let status_line = head.lines().next().unwrap_or_default();
    anyhow::ensure!((200..300).contains(&code), BadAnswer(format!("HTTP {code}: {status_line}")));
    Ok(body)
}

pub(crate) async fn http_exchange_raw(target: &HttpUrl, req: &[u8], timeout: Duration) -> anyhow::Result<(u16, String, String)> {
    tokio::time::timeout(timeout, async {
        let mut s = TcpStream::connect((target.host.as_str(), target.port))
            .await
            .with_context(|| format!("connect {}:{}", target.host, target.port))?;
        s.write_all(req).await.context("send HTTP request")?;
        let mut buf = Vec::with_capacity(4096);
        let mut chunk = [0u8; 4096];
        loop {
            let n = s.read(&mut chunk).await.context("read HTTP response")?;
            if n == 0 {
                break;
            }
            if buf.len() + n > MAX_HTTP_BYTES {
                // A cut-off XML/SOAP body would parse into wrong or missing values: refuse it.
                bail!(BadAnswer(format!("HTTP response from {}:{} larger than {MAX_HTTP_BYTES} bytes", target.host, target.port)));
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        parse_http_raw(&buf)
    })
    .await
    .map_err(|_| anyhow::anyhow!("HTTP timeout to {}:{}", target.host, target.port))?
}

pub fn parse_http_raw(raw: &[u8]) -> anyhow::Result<(u16, String, String)> {
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .filter(|&p| p <= MAX_HEADER_BYTES)
        .ok_or_else(|| anyhow::anyhow!("malformed HTTP response"))?;
    let head = String::from_utf8_lossy(&raw[..sep]).into_owned();
    let status_line = head.lines().next().unwrap_or_default();
    let code: u16 = status_line.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    let chunked = head.lines().any(|l| {
        l.split_once(':')
            .is_some_and(|(k, v)| k.trim().eq_ignore_ascii_case("transfer-encoding") && v.to_ascii_lowercase().contains("chunked"))
    });
    let body = &raw[sep + 4..];
    let decoded = if chunked { decode_chunked(body).ok_or_else(|| anyhow::anyhow!("invalid chunked HTTP body"))? } else { body.to_vec() };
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
    for svc in xml_blocks(xml, "service") {
        let Some(stype) = xml_tag_text(svc, "serviceType") else {
            continue;
        };
        let Some(ctrl) = xml_tag_text(svc, "controlURL") else {
            continue;
        };
        if wan_common.is_none() && stype.contains(":service:WANCommonInterfaceConfig:") {
            wan_common = Some((stype, ctrl));
        } else if wan_conn.is_none() && (stype.contains(":service:WANIPConnection:") || stype.contains(":service:WANPPPConnection:")) {
            wan_conn = Some((stype, ctrl));
        }
    }

    IgdEndpoints { base: base.clone(), model, friendly_name, manufacturer: mfg, model_number, presentation_url, wan_common, wan_conn }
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
