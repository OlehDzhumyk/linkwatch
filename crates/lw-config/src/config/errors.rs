//! The errors of the main configuration: the line, a known key and a fixed text (`toml_text`).

use super::Config;
use crate::toml_text::{Format, describe, line_no, locate, position};

/// Each key and table name of the configuration. An error names these. A test compares the
/// list with the reader (`compat_tests`).
pub(crate) const KEYS: &[&str] = &[
    "accept",
    "advisor",
    "alerts",
    "bearer_token",
    "bundle_max_age_days",
    "bundle_share_pct",
    "classify",
    "compress_old",
    "cooldown_s",
    "critical_free_bytes",
    "daily_max_age_days",
    "data_dir",
    "debounce",
    "debounce_s",
    "degraded_gw_rtt_ms",
    "degraded_loss_pct",
    "degraded_net_rtt_ms",
    "digest",
    "dns_name",
    "dns_s",
    "dns_servers",
    "duration_s",
    "enabled",
    "evidence",
    "file",
    "first_after_s",
    "fsync_s",
    "gateway",
    "heartbeat_s",
    "host_s",
    "interfaces",
    "internet",
    "internet6",
    "interval_min",
    "interval_s",
    "intervals",
    "ipv6",
    "isp_hop",
    "isp_hop_auto",
    "isp_rediscover_s",
    "label",
    "lan_s",
    "lang",
    "level",
    "listen",
    "max_age_days",
    "max_bytes",
    "min_free_bytes",
    "min_outage_s",
    "name",
    "nvd_api_key",
    "peak_end",
    "peak_interval_min",
    "peak_start",
    "point",
    "probe_ms",
    "probe_timeout_ms",
    "profile",
    "queue",
    "retention",
    "role",
    "router",
    "scan_s",
    "security_events",
    "site",
    "speed",
    "storage",
    "stun",
    "survey_s",
    "targets",
    "tcp",
    "tcp6",
    "tcp_s",
    "timeout_s",
    "token",
    "upnp",
    "upnp_url",
    "urls",
    "view",
    "warmup_ms",
    "web",
    "webhook_url",
    "wifi_s",
    "window",
    "window_s",
];

/// Each word of a key with a list of permitted values. The same test compares it with the reader.
pub(crate) const VALUES: &[&str] = &[
    "auto", "basic", "detailed", "diagnose", "en", "ethernet", "light", "monthly", "off", "open", "other", "standard", "token", "uk",
    "weekly", "wifi",
];

const FORMAT: Format = Format { keys: KEYS, values: VALUES, unknown: None, missing: None };

/// Reads and validates `text`. A validation message starts with its key, so its line is known when
/// the key, or its table, is in the file.
pub(super) fn load(text: &str) -> anyhow::Result<Config> {
    let cfg = Config::from_toml(text)?;
    cfg.validate().map_err(|e| {
        let msg = e.to_string();
        let key = msg.split([' ', ':']).next().unwrap_or_default();
        match locate(text, key) {
            Some(at) => anyhow::anyhow!("line {}: {msg}", line_no(text, at)),
            None => anyhow::anyhow!(msg),
        }
    })?;
    Ok(cfg)
}

/// The text is not TOML.
pub(super) fn syntax(text: &str, e: &toml::de::Error) -> anyhow::Error {
    anyhow::anyhow!(describe(text, e.span().map(|s| s.start), e.message(), &FORMAT))
}

/// The text is TOML, but a key or a value is wrong. `e` comes from a table without positions;
/// `path` is its key when `e` cannot know it.
pub(super) fn typed(text: &str, e: &toml::de::Error, path: Option<&str>) -> anyhow::Error {
    let again = toml::from_str::<Config>(text).err();
    anyhow::anyhow!(describe(text, position(text, e, again.as_ref(), path, &FORMAT), e.message(), &FORMAT))
}
