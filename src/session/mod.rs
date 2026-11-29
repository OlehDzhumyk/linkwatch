//! The one loader that turns a session folder into results (docs/ARCHITECTURE.md §3.2, P1).
//!
//! `linkwatch analyze`, `compare`, `support-report`, the web report, the web compare and the web
//! support pack all call [`load`]. The same session gives the same [`Report`] on every surface.
//! Surfaces keep their own formatting; they hold no loading code.

use crate::analyze::{Report, RouterLine};
use crate::model::{NetworkFingerprint, SessionMeta, Stream};
use crate::store;
use acc::Acc;
use chrono::{DateTime, Utc};
use std::path::Path;

mod acc;
mod cap;
mod live;
pub use live::LiveSession;

#[cfg(test)]
mod live_tests;
#[cfg(test)]
mod tests;

/// Options for [`load`].
#[derive(Debug, Clone, Default)]
pub struct LoadOpts {
    /// Recompute the path state of every sample with the current classifier, instead of using the
    /// state recorded at the time (`linkwatch analyze --reclassify`, see `analyze::reclassify`).
    pub reclassify: bool,
    /// Cable-modem event log lines to match with outages (see `analyze::parse_router_log`).
    pub router_log: Vec<RouterLine>,
    /// Most lines read from each stream by [`load`]. `None` reads everything (the CLI).
    ///
    /// The web sets this limit to keep one request inside the memory and time budget of a small
    /// device. A stream that is longer than the limit is cut: the newest lines are analysed and
    /// the oldest are left out (`cap`). The report says so in `monitor_gaps` and in a finding
    /// (`f_lines_cut`). [`LiveSession`] reads only new lines, so it has no limit and ignores this.
    pub max_lines: Option<usize>,
}

/// What one session folder gives: its identity, the network fingerprint, the clock facts, the
/// time ranges with no data, and the analyzer [`Report`].
#[derive(Debug, Clone)]
pub struct SessionResult {
    pub id: String,
    pub label: String,
    pub meta: Option<SessionMeta>,
    pub network: NetworkFingerprint,
    pub clock_synced: Option<bool>,
    pub clock_jumps: usize,
    pub gaps: Vec<(DateTime<Utc>, DateTime<Utc>)>,
    pub report: Report,
}

/// Reads the session in `dir` and analyses it.
///
/// Malformed lines are skipped and counted in `report.monitor_gaps`. Fails only when `dir` is
/// not a directory.
pub fn load(dir: &Path, opts: &LoadOpts) -> anyhow::Result<SessionResult> {
    let mut acc = Acc::new(dir, opts)?;
    // Samples must be in order per interface; the other streams are used as sets.
    for st in Stream::ALL {
        let cut = opts.max_lines.and_then(|max| cap::plan(dir, st, max));
        let mut it = match &cut {
            Some(c) => store::read::iter_since(dir, st, c.first_day),
            None => store::read::iter(dir, st),
        };
        let mut left_out = cut.as_ref().map_or(0, |c| c.skip);
        let mut first_ts = None;
        for env in it.by_ref() {
            if left_out > 0 {
                left_out -= 1;
                continue;
            }
            first_ts.get_or_insert(env.ts);
            acc.push(env);
        }
        acc.skipped += it.skipped();
        if let (Some(c), Some(max)) = (cut, opts.max_lines) {
            tracing::warn!("session {}: stream {st:?} is longer than {max} lines; the oldest {} are left out", acc.id, c.dropped);
            acc.note_cut(st, c.dropped, max, first_ts);
        }
    }
    Ok(acc.result(opts))
}

fn format_session_label(id: &str, meta: Option<&SessionMeta>) -> String {
    let Some(m) = meta else {
        return id.to_string();
    };
    match (&m.point, &m.label) {
        (Some(p), Some(l)) => format!("{p} ({l})"),
        (Some(p), None) => p.clone(),
        (None, Some(l)) => format!("{l} ({})", m.host),
        (None, None) => format!("{} ({id})", m.host),
    }
}

fn merge_fingerprint(dst: &mut NetworkFingerprint, src: &NetworkFingerprint) {
    if dst.gateway_ip.is_none() {
        dst.gateway_ip = src.gateway_ip;
    }
    if dst.gateway_mac.is_none() {
        dst.gateway_mac = src.gateway_mac.clone();
    }
    if dst.subnet.is_none() {
        dst.subnet = src.subnet.clone();
    }
    if dst.isp_hop.is_none() {
        dst.isp_hop = src.isp_hop;
    }
    for b in &src.bssids {
        if !dst.bssids.iter().any(|x| x.eq_ignore_ascii_case(b)) {
            dst.bssids.push(b.to_ascii_lowercase());
        }
    }
}
