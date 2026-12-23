//! Validation of a loaded [`Config`]: ranges and combinations, one message per rule. A message
//! starts with the dotted key (`Config::load` finds its line), then a fixed text.

use super::{Config, parse_hhmm, parse_webhook_url};

/// One day in seconds: the upper bound of a slow interval.
const DAY_S: u64 = 86_400;

impl Config {
    pub fn validate(&self) -> anyhow::Result<()> {
        self.validate_inputs()?;
        self.validate_target_family()?;
        self.validate_v6_targets()?;
        self.validate_intervals()?;
        self.validate_classify()?;
        self.validate_speed_and_storage()?;
        self.validate_services()
    }

    /// Probe interval, targets, interface names and the speed test inputs.
    fn validate_inputs(&self) -> anyhow::Result<()> {
        anyhow::ensure!(self.intervals.probe_ms >= 200, "intervals.probe_ms must be >= 200");
        anyhow::ensure!(self.intervals.probe_timeout_ms < self.intervals.probe_ms, "intervals.probe_timeout_ms must be < probe_ms");
        anyhow::ensure!(self.classify.debounce.is_none_or(|v| v >= 1), "classify.debounce must be >= 1");
        anyhow::ensure!(self.classify.window.is_none_or(|v| v >= 1), "classify.window must be >= 1");
        anyhow::ensure!(
            !self.targets.internet.is_empty() || !self.targets.tcp.is_empty(),
            "targets.internet and targets.tcp are empty: give at least one internet target"
        );
        let mut names = std::collections::HashSet::new();
        for (n, i) in self.interfaces.iter().enumerate() {
            anyhow::ensure!(!i.name.is_empty() && i.name.len() < 16, "interfaces[{n}].name must be 1 to 15 bytes long");
            anyhow::ensure!(names.insert(&i.name), "interfaces[{n}].name is the name of an earlier interface: list each interface once");
        }
        for (n, u) in self.speed.urls.iter().enumerate() {
            anyhow::ensure!(u.starts_with("http://"), "speed.urls[{n}] must start with http://");
        }
        parse_hhmm(&self.speed.peak_start).map_err(|e| anyhow::anyhow!("speed.peak_start: {e}"))?;
        parse_hhmm(&self.speed.peak_end).map_err(|e| anyhow::anyhow!("speed.peak_end: {e}"))?;
        Ok(())
    }

    /// The probes are IPv4 only: an IPv6 target is an error, not a target that is never asked.
    /// (`targets.tcp` takes both: the TCP probe opens a socket of the family of the address.)
    fn validate_target_family(&self) -> anyhow::Result<()> {
        let t = &self.targets;
        let lists = [
            ("gateway", t.gateway.as_slice()),
            ("isp_hop", t.isp_hop.as_slice()),
            ("internet", &t.internet),
            ("dns_servers", &t.dns_servers),
        ];
        for (key, list) in lists {
            if let Some(n) = list.iter().position(|ip| ip.is_ipv6()) {
                let index = if matches!(key, "internet" | "dns_servers") { format!("[{n}]") } else { String::new() };
                anyhow::bail!("targets.{key}{index} is an IPv6 address; only IPv4 addresses work here");
            }
        }
        // Task 0225: the STUN probe asks IPv4 servers only.
        for (n, s) in t.stun.iter().enumerate() {
            anyhow::ensure!(s.is_ipv4(), "targets.stun[{n}] is an IPv6 address; only IPv4 addresses work here");
            anyhow::ensure!(s.port() != 0, "targets.stun[{n}] has port 0");
        }
        Ok(())
    }

    fn validate_intervals(&self) -> anyhow::Result<()> {
        let iv = &self.intervals;
        anyhow::ensure!(iv.probe_ms <= 60_000, "intervals.probe_ms must be <= 60000");
        for (name, v) in [
            ("dns_s", iv.dns_s),
            ("tcp_s", iv.tcp_s),
            ("wifi_s", iv.wifi_s),
            ("survey_s", iv.survey_s),
            ("scan_s", iv.scan_s),
            ("heartbeat_s", iv.heartbeat_s),
            ("isp_rediscover_s", iv.isp_rediscover_s),
            ("host_s", iv.host_s),
            ("lan_s", iv.lan_s),
        ] {
            anyhow::ensure!(v <= DAY_S, "intervals.{name} must be <= {DAY_S}");
        }
        anyhow::ensure!(iv.lan_s == 0 || iv.lan_s >= 60, "intervals.lan_s must be 0 (off) or >= 60");
        anyhow::ensure!((1..=60).contains(&iv.heartbeat_s), "intervals.heartbeat_s must be 1..=60");
        Ok(())
    }

    fn validate_classify(&self) -> anyhow::Result<()> {
        let iv = &self.intervals;
        let c = &self.classify;
        anyhow::ensure!(c.debounce.is_none_or(|v| v <= 1000), "classify.debounce must be <= 1000");
        anyhow::ensure!(c.window.is_none_or(|v| v <= 3600), "classify.window must be <= 3600");
        for (name, v, max) in [("debounce_s", c.debounce_s, 600.0), ("window_s", c.window_s, 3600.0)] {
            if let Some(v) = v {
                anyhow::ensure!(v.is_finite() && v > 0.0 && v <= max, "classify.{name} must be > 0 and <= {max}");
            }
        }
        // Tick-based values (old files) are bounded in seconds too: ticks x probe interval.
        anyhow::ensure!(c.debounce_secs(iv.probe_ms) <= 600.0, "classify.debounce is longer than 600 s at this probe interval");
        anyhow::ensure!(c.window_secs(iv.probe_ms) <= 3600.0, "classify.window is longer than 3600 s at this probe interval");
        for (name, v) in [
            ("degraded_loss_pct", c.degraded_loss_pct),
            ("degraded_gw_rtt_ms", c.degraded_gw_rtt_ms),
            ("degraded_net_rtt_ms", c.degraded_net_rtt_ms),
        ] {
            anyhow::ensure!(v.is_finite() && v > 0.0, "classify.{name} must be > 0");
        }
        Ok(())
    }

    fn validate_speed_and_storage(&self) -> anyhow::Result<()> {
        let sp = &self.speed;
        let st = &self.storage;
        anyhow::ensure!(sp.timeout_s >= 1 && sp.timeout_s <= 600, "speed.timeout_s must be 1..=600");
        anyhow::ensure!(sp.duration_s >= 1 && sp.duration_s <= sp.timeout_s, "speed.duration_s must be 1..=timeout_s");
        anyhow::ensure!(sp.warmup_ms < sp.duration_s * 1000, "speed.warmup_ms must be < duration_s");
        anyhow::ensure!(sp.max_bytes >= 1024 * 1024, "speed.max_bytes must be >= 1 MiB");
        anyhow::ensure!(sp.first_after_s <= 7 * DAY_S, "speed.first_after_s must be <= 7 days");
        anyhow::ensure!(
            (1..=7 * 24 * 60).contains(&sp.interval_min) && (1..=7 * 24 * 60).contains(&sp.peak_interval_min),
            "speed.interval_min and speed.peak_interval_min must be 1..=10080"
        );
        anyhow::ensure!(!sp.enabled || !sp.urls.is_empty(), "speed.urls is empty while speed.enabled = true");
        anyhow::ensure!(st.critical_free_bytes <= st.min_free_bytes, "storage.critical_free_bytes must be <= min_free_bytes");
        anyhow::ensure!((1..=1_000_000).contains(&st.queue), "storage.queue must be 1..=1000000");
        anyhow::ensure!((1..=3600).contains(&st.fsync_s), "storage.fsync_s must be 1..=3600");
        // The fix names the key and the limit.
        if let Some((_, fix)) = st.retention.problem() {
            anyhow::bail!("storage.retention is outside its limits; fix: {fix}");
        }
        Ok(())
    }

    /// The web token, the router, the advisor and the alert webhook.
    fn validate_services(&self) -> anyhow::Result<()> {
        if let Some(t) = &self.web.token {
            anyhow::ensure!(crate::credentials::token_rule_ok(t), "web.token must be at least 16 characters of [A-Za-z0-9_-]");
        }
        anyhow::ensure!((5..=3600).contains(&self.router.interval_s), "router.interval_s must be 5..=3600");
        if let Some(u) = &self.router.upnp_url {
            super::parse_http_url(u).map_err(|e| anyhow::anyhow!("router.upnp_url: {e}"))?;
        }
        for (n, code) in self.advisor.accept.iter().enumerate() {
            anyhow::ensure!(
                super::risks::is_acceptable(code),
                "advisor.accept[{n}] is not an acceptable risk code (acceptable: {})",
                super::risks::acceptable_codes().join(", ")
            );
        }
        anyhow::ensure!((5..=86_400).contains(&self.alerts.min_outage_s), "alerts.min_outage_s must be 5..=86400");
        anyhow::ensure!((10..=86_400).contains(&self.alerts.cooldown_s), "alerts.cooldown_s must be 10..=86400");
        let webhook = |url: &str| parse_webhook_url(url).map_err(|e| anyhow::anyhow!("alerts.webhook_url: {e}"));
        if self.alerts.enabled {
            let url = self
                .alerts
                .webhook_url
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("alerts.webhook_url must be set when alerts.enabled = true"))?;
            webhook(url)?;
        } else if let Some(url) = &self.alerts.webhook_url {
            webhook(url)?;
        }
        Ok(())
    }
}
