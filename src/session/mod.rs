//! The one loader that turns a session folder into results (docs/ARCHITECTURE.md §3.2, P1).
//!
//! `linkwatch analyze`, `compare`, `support-report`, the web report, the web compare and the web
//! support pack all call [`load`]. The same session gives the same report on every surface.
//! Surfaces keep their own formatting; they hold no loading code. The result type,
//! [`SessionResult`], is a plain value of the core (`analyze`), so `compare` needs no loader.

use crate::analyze::RouterLine;
pub use crate::analyze::SessionResult;
use crate::model::{Envelope, NetworkFingerprint, SessionMeta, Stream};
use crate::store;
use acc::Acc;
use std::path::Path;

mod acc;
mod by_time;
mod cap;
pub(crate) use cap::Capped;
mod live;
pub use live::LiveSession;

#[cfg(test)]
pub(crate) mod analysis_tests;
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
    /// (`f_lines_cut`). The ISP hop rule still sees the lines left out (`seed_hop`).
    /// [`LiveSession`] reads only new lines, so it has no limit and ignores this.
    pub max_lines: Option<usize>,
}

/// Reads the session in `dir` and analyses it.
///
/// Samples and events come in time order (`by_time`); the other streams are used as sets.
/// Malformed lines are skipped and counted in `report.monitor_gaps`. Fails only when `dir` is
/// not a directory.
pub fn load(dir: &Path, opts: &LoadOpts) -> anyhow::Result<SessionResult> {
    let mut acc = Acc::new(dir, opts)?;
    let (mut samples, mut events) = (Reader::open(dir, Stream::Samples, opts), Reader::open(dir, Stream::Events, opts));
    if samples.it.dropped() > 0
        && let Some(first) = samples.peek()
    {
        seed_hop(dir, &mut acc, first.clone());
    }
    by_time::ByTime::new(samples.by_ref(), events.by_ref()).for_each(|env| acc.push(env));
    samples.done(&mut acc, opts);
    events.done(&mut acc, opts);
    for st in Stream::ALL.into_iter().filter(|s| !matches!(s, Stream::Samples | Stream::Events)) {
        let mut it = Reader::open(dir, st, opts);
        it.by_ref().for_each(|env| acc.push(env));
        it.done(&mut acc, opts);
    }
    Ok(acc.result(opts))
}

/// The ISP hop state does not start over at the line cap: the sample lines that the cap left
/// out (up to `first`, the first sample kept), and the events up to `first`, go into it
/// (`analyze::hop::HopKnown::seed`). One more read of those lines; nothing is kept in memory.
fn seed_hop(dir: &Path, acc: &mut Acc, first: Envelope) {
    let left_out = store::read::iter(dir, Stream::Samples).take_while(|e| (e.seq, &e.run) != (first.seq, &first.run));
    let events = store::read::iter(dir, Stream::Events).take_while(|e| crate::analyze::hop::event_first(e, &first));
    by_time::ByTime::new(left_out, events).for_each(|e| acc.seed_hop(&e));
}

/// One stream of [`load`], with the time of its first line for the note of a cut.
struct Reader {
    stream: Stream,
    it: cap::Capped,
    first_ts: Option<chrono::DateTime<chrono::Utc>>,
    peeked: Option<Envelope>,
}

impl Reader {
    fn open(dir: &Path, stream: Stream, opts: &LoadOpts) -> Self {
        Self { stream, it: cap::Capped::open(dir, stream, opts.max_lines, None), first_ts: None, peeked: None }
    }

    fn peek(&mut self) -> Option<&Envelope> {
        if self.peeked.is_none() {
            self.peeked = self.it.next();
        }
        self.peeked.as_ref()
    }

    /// Counts the skipped lines and notes a cut at the line limit.
    fn done(self, acc: &mut Acc, opts: &LoadOpts) {
        acc.skipped += self.it.skipped();
        if let (dropped @ 1.., Some(max)) = (self.it.dropped(), opts.max_lines) {
            tracing::warn!("session {}: stream {:?} is longer than {max} lines; the oldest {dropped} are left out", acc.id, self.stream);
            acc.note_cut(self.stream, dropped, max, self.first_ts);
        }
    }
}

impl Iterator for Reader {
    type Item = Envelope;

    fn next(&mut self) -> Option<Self::Item> {
        let env = self.peeked.take().or_else(|| self.it.next())?;
        self.first_ts.get_or_insert(env.ts);
        Some(env)
    }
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
