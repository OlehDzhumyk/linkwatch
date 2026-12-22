//! Optional ntfy alert notifications (HTTP, or HTTPS with `lw-tls`; non-blocking, rate-limited).

use crate::config::{Alerts, WebhookTarget, parse_webhook_url};
use crate::limits::MAX_TOKEN_CHARS;
use crate::{local_prefixes, redact, title};
use chrono::{DateTime, TimeDelta, Utc};
use rustls::pki_types::ServerName;
use std::collections::HashMap;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};
use tracing::{debug, warn};

const CHANNEL_CAP: usize = 32;
const MAX_COOLDOWN_KEYS: usize = 256;
const POST_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct AlertMsg {
    pub key: String,
    pub title: String,
    pub body: String,
    pub urgent: bool,
}

#[derive(Clone)]
pub struct Notifier {
    tx: mpsc::Sender<AlertMsg>,
}

impl Notifier {
    /// Queues an alert without blocking the caller; drops if the channel is full.
    pub fn send(&self, msg: AlertMsg) {
        if let Err(e) = self.tx.try_send(msg) {
            debug!("alert dropped (queue full or closed): {e}");
        }
    }
}

pub fn channel() -> (Notifier, mpsc::Receiver<AlertMsg>) {
    let (tx, rx) = mpsc::channel(CHANNEL_CAP);
    (Notifier { tx }, rx)
}

#[derive(Debug, Default)]
pub struct CooldownTracker {
    last: HashMap<String, DateTime<Utc>>,
}

impl CooldownTracker {
    pub fn allow(&mut self, key: &str, now: DateTime<Utc>, cooldown_s: u64) -> bool {
        if let Some(&prev) = self.last.get(key)
            && now - prev < TimeDelta::seconds(cooldown_s as i64)
        {
            return false;
        }
        if self.last.len() >= MAX_COOLDOWN_KEYS
            && !self.last.contains_key(key)
            && let Some(oldest) = self.last.iter().min_by_key(|(_, ts)| *ts).map(|(k, _)| k.clone())
        {
            self.last.remove(&oldest);
        }
        self.last.insert(key.to_string(), now);
        true
    }
}

fn strip_controls(v: &str) -> String {
    v.chars().filter(|&c| !c.is_control()).collect()
}

fn sanitize_hdr(v: &str) -> String {
    strip_controls(v).chars().take(MAX_TOKEN_CHARS).collect()
}

/// Builds an HTTP/1.1 POST request for an ntfy topic (owner 2026-12-08: alerts go to the web UI and
/// ntfy only). ntfy shows a raw body as the message, so the body is the plain text of the alert.
/// The push never shows a MAC, an SSID or a non-public address (`redact`); the full text stays in the
/// local record. The title goes in the `Title` header (a non-ASCII title as RFC 2047, cut to one bound
/// in header bytes, see `title`); a title that is empty after `strip_controls` has no header, so ntfy
/// shows the topic.
pub fn build_http_request(t: &WebhookTarget, bearer: Option<&str>, msg: &AlertMsg) -> Vec<u8> {
    let host_hdr = if (t.https && t.port == 443) || (!t.https && t.port == 80) { t.host.clone() } else { format!("{}:{}", t.host, t.port) };
    let mut req = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: linkwatch\r\nContent-Type: text/plain; charset=utf-8\r\nPriority: {}\r\n",
        t.path,
        host_hdr,
        if msg.urgent { "high" } else { "default" }
    );
    let owned = local_prefixes::read();
    let title = strip_controls(&redact::redact(&msg.title, &owned));
    if !title.is_empty() {
        req.push_str(&format!("Title: {}\r\n", title::header_value(&title)));
    }
    if let Some(tok) = bearer.filter(|s| !s.is_empty()) {
        req.push_str(&format!("Authorization: Bearer {}\r\n", sanitize_hdr(tok)));
    }
    let body = redact::redact(&msg.body, &owned);
    req.push_str(&format!("Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()));
    req.into_bytes()
}

pub async fn post_alert(cfg: &Alerts, msg: &AlertMsg) -> anyhow::Result<u16> {
    let url = cfg.webhook_url.as_deref().ok_or_else(|| anyhow::anyhow!("alerts.webhook_url is not set"))?;
    let target = parse_webhook_url(url)?;
    let req = build_http_request(&target, cfg.bearer_token.as_deref(), msg);

    tokio::time::timeout(POST_TIMEOUT, async {
        let tcp = TcpStream::connect((target.host.as_str(), target.port)).await?;
        let mut head_buf = Vec::with_capacity(2048);
        let mut chunk = [0u8; 1024];
        if target.https {
            let connector = crate::tls::connector()?;
            let sni = ServerName::try_from(target.host.clone()).map_err(|_| anyhow::anyhow!("invalid TLS host: {}", target.host))?;
            let mut tls = connector.connect(sni, tcp).await?;
            tls.write_all(&req).await?;
            while head_buf.len() < 8192 {
                let n = tls.read(&mut chunk).await?;
                if n == 0 {
                    break;
                }
                head_buf.extend_from_slice(&chunk[..n]);
                if head_buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
        } else {
            let mut tcp = tcp;
            tcp.write_all(&req).await?;
            while head_buf.len() < 8192 {
                let n = tcp.read(&mut chunk).await?;
                if n == 0 {
                    break;
                }
                head_buf.extend_from_slice(&chunk[..n]);
                if head_buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
        }
        let status: u16 = String::from_utf8_lossy(&head_buf)
            .lines()
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        anyhow::ensure!((200..300).contains(&status), "webhook returned HTTP {status}");
        Ok(status)
    })
    .await
    .map_err(|_| anyhow::anyhow!("webhook POST timed out"))?
}

/// Dispatches queued ntfy alerts until `shutdown` becomes true.
pub async fn run_loop(cfg: Alerts, mut rx: mpsc::Receiver<AlertMsg>, mut shutdown: watch::Receiver<bool>) {
    let mut tracker = CooldownTracker::default();
    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    return;
                }
            }
            maybe = rx.recv() => {
                let Some(msg) = maybe else { return; };
                if !tracker.allow(&msg.key, Utc::now(), cfg.cooldown_s) {
                    continue;
                }
                if let Err(e) = post_alert(&cfg, &msg).await {
                    // The key is also the cooldown key: only the line has the alias (task 0560).
                    warn!(key = %lw_model::alias_mac_names(&msg.key), "alert delivery failed: {e:#}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_http_and_https_urls_and_rejects_invalid() {
        assert_eq!(
            parse_webhook_url("https://ntfy.example.com/linkwatch").unwrap(),
            WebhookTarget { https: true, host: "ntfy.example.com".into(), port: 443, path: "/linkwatch".into() }
        );
        assert_eq!(
            parse_webhook_url("http://127.0.0.1:9000/hook").unwrap(),
            WebhookTarget { https: false, host: "127.0.0.1".into(), port: 9000, path: "/hook".into() }
        );
        assert!(parse_webhook_url("ftp://127.0.0.1/x").is_err());
        assert!(parse_webhook_url("http://user:pw@127.0.0.1/hook").is_err());
        assert!(parse_webhook_url("http://").is_err());
    }

    #[test]
    fn cooldown_suppresses_within_window_and_caps_entries() {
        let mut tr = CooldownTracker::default();
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        assert!(tr.allow("k1", t0, 300));
        assert!(!tr.allow("k1", t0 + TimeDelta::seconds(120), 300));
        assert!(tr.allow("k1", t0 + TimeDelta::seconds(301), 300));

        for i in 0..300 {
            assert!(tr.allow(&format!("key-{i}"), t0 + TimeDelta::seconds(i), 10));
        }
        assert!(tr.last.len() <= MAX_COOLDOWN_KEYS);
    }

    #[test]
    fn builds_ntfy_compatible_post_request() {
        let target = parse_webhook_url("https://ntfy.example.com:8443/alerts").unwrap();
        // (title of the alert, `Title` header that ntfy gets)
        let rows = [
            ("Line down\r\nInjected", Some("Line downInjected")),
            ("linkwatch security alert: rogue_gateway (high)", Some("linkwatch security alert: rogue_gateway (high)")),
            ("", None),
            ("\r\n", None),
        ];
        for (title, header) in rows {
            let body = "ISP hop unreachable for 60s\nНемає зв'язку".to_string();
            let msg = AlertMsg { key: "outage".into(), title: title.into(), body: body.clone(), urgent: true };
            let raw = String::from_utf8(build_http_request(&target, Some("tok123"), &msg)).unwrap();
            let (head, sent) = raw.split_once("\r\n\r\n").unwrap();
            assert_eq!(sent, body, "ntfy shows the request body as the message");
            let head: Vec<&str> = head.split("\r\n").collect();
            assert_eq!(head[0], "POST /alerts HTTP/1.1");
            assert_eq!(head.iter().find_map(|l| l.strip_prefix("Title: ")), header, "{title:?}");
            for line in [
                "Host: ntfy.example.com:8443".to_string(),
                "Content-Type: text/plain; charset=utf-8".to_string(),
                "Priority: high".to_string(),
                "Authorization: Bearer tok123".to_string(),
                format!("Content-Length: {}", body.len()),
            ] {
                assert!(head.contains(&line.as_str()), "{line} not in {head:?}");
            }
        }
    }
    fn request(title: &str, body: &str) -> (Vec<String>, String) {
        let target = parse_webhook_url("https://ntfy.example.com/alerts").unwrap();
        let msg = AlertMsg { key: "k".into(), title: title.into(), body: body.into(), urgent: false };
        let raw = String::from_utf8(build_http_request(&target, Some("tok123"), &msg)).unwrap();
        let (head, sent) = raw.split_once("\r\n\r\n").unwrap();
        (head.split("\r\n").map(String::from).collect(), sent.to_string())
    }

    fn b64_value(c: u8) -> u32 {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().position(|&x| x == c).expect("base64 char") as u32
    }

    /// Decodes a `Title` header with RFC 2047 words back to text; `None` when it is not one.
    /// Each word must hold whole characters, as RFC 2047 says.
    fn decode_words(header: &str) -> Option<String> {
        let mut out = String::new();
        for word in header.split(' ') {
            assert!(word.len() <= 75, "an encoded-word has at most 75 characters: {word}");
            let b64 = word.strip_prefix("=?UTF-8?B?")?.strip_suffix("?=")?.as_bytes();
            let (mut bytes, mut acc, mut bits) = (Vec::new(), 0u32, 0u32);
            for &c in b64.iter().filter(|&&c| c != b'=') {
                acc = acc << 6 | b64_value(c);
                bits += 6;
                if bits >= 8 {
                    bits -= 8;
                    bytes.push((acc >> bits) as u8);
                    acc &= (1 << bits) - 1;
                }
            }
            out.push_str(std::str::from_utf8(&bytes).expect("a word never cuts a character"));
        }
        Some(out)
    }

    #[test]
    fn a_non_ascii_title_goes_as_rfc_2047_and_decodes_to_the_same_text() {
        let long_uk = "Збій мережі на каналі Wi-Fi: немає зв'язку з провайдером понад хвилину".to_string();
        let emoji = "🔴".repeat(30);
        let rows = ["Збій мережі", "🔴 line down", long_uk.as_str(), emoji.as_str(), "Line down: ä"];
        for title in rows {
            let (head, _) = request(title, "body");
            let header = head.iter().find_map(|l| l.strip_prefix("Title: ")).unwrap_or_else(|| panic!("no Title for {title:?}"));
            assert!(header.is_ascii(), "{title:?} -> {header}");
            assert_eq!(decode_words(header).as_deref(), Some(title), "{header}");
        }
        let (head, _) = request(&"ж".repeat(100), "body");
        let header = head.iter().find_map(|l| l.strip_prefix("Title: ")).unwrap();
        assert!(header.split(' ').count() > 1, "a long title is split in words: {header}");
        // ntfy reads an ASCII title as it is.
        assert_eq!(request("Network down (high)", "b").0.iter().find_map(|l| l.strip_prefix("Title: ")), Some("Network down (high)"));
    }

    #[test]
    fn a_push_has_no_mac_and_no_private_address_but_keeps_the_role_words() {
        // (what the detectors write in `detail`, what the push shows). Fixture values only.
        let rows = [
            (
                "[eth0] gateway 192.0.2.1 MAC changed from 02:00:00:aa:bb:01 to 02:00:00:AA:BB:02",
                "[eth0] gateway <private address> MAC changed from <mac> to <mac>",
            ),
            (
                "gateway 10.0.0.1 has different MACs across interfaces: eth0=02:00:00:00:00:01 vs wlan0=02-00-00-00-00-02",
                "gateway <private address> has different MACs across interfaces: eth0=<mac> vs wlan0=<mac>",
            ),
            (
                "unknown BSSID 02:00:00:00:00:09 (ch Some(6), Some(-40) dBm) advertising our SSID \"x\"",
                "unknown BSSID <mac> (ch Some(6), Some(-40) dBm) advertising our network",
            ),
            (
                "default gateway changed from 192.168.1.1 to 172.16.0.7.",
                "default gateway changed from <private address> to <private address>.",
            ),
            ("DHCP server changed from 100.64.0.1 to 169.254.1.1", "DHCP server changed from <private address> to <private address>"),
            // No MAC field in the detail: only the addresses change.
            ("DHCP server changed from 192.0.2.1 to 198.51.100.7", "DHCP server changed from <private address> to <private address>"),
            // A public address is no private data: it stays, the private answer does not.
            (
                "DNS 8.8.8.8 returned non-public IP 10.0.0.9 for example.com",
                "DNS 8.8.8.8 returned non-public IP <private address> for example.com",
            ),
            ("DNS 10.0.0.53:53 timed out", "DNS <private address>:53 timed out"),
            // Text that only looks like an address stays.
            (
                "ISP hop unreachable for 60s at 12:30:45, version 1.2.3, ch 36",
                "ISP hop unreachable for 60s at 12:30:45, version 1.2.3, ch 36",
            ),
            ("Немає зв'язку зі шлюзом 192.168.0.1", "Немає зв'язку зі шлюзом <private address>"),
        ];
        for (detail, shown) in rows {
            let (head, sent) = request("linkwatch security alert: gateway_mac_change (high)", detail);
            assert_eq!(sent, shown);
            assert!(head.contains(&format!("Content-Length: {}", shown.len())), "{head:?}");
            assert!(head.contains(&"Title: linkwatch security alert: gateway_mac_change (high)".to_string()));
        }
        // The token stays in its header and in no other place.
        let (head, sent) = request("t", "body");
        assert!(head.contains(&"Authorization: Bearer tok123".to_string()) && !sent.contains("tok123"));
    }
}
