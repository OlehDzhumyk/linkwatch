//! Totals of one run of a session: what `summary.json` says when the session closes.
//!
//! `availability_pct` follows the rule of the report (task 0192), because the session list shows it:
//! see [`PathTicks`] and docs/ARCHITECTURE.md §3.2. So does the verdict of a run that measured
//! too little to be called healthy (`lw_core::verdict::unmeasured`, task 0390).

use super::Ctx;
use crate::classify::{has_link, is_bad, is_no_link_tick};
use crate::clock;
use crate::live::LiveSnapshot;
use crate::model::*;
use std::collections::BTreeMap;
use std::time::Duration;

#[cfg(test)]
mod tests;

/// The ticks of one path as the report counts them (`analyze`, stages `ingest` and
/// `iface_report`): every bad tick of the instantaneous state, not the debounced one, so a drop
/// of 1 s counts. A tick without link that takes no part (`classify::is_no_link_tick`) is not
/// measured; it only counts as seen.
/// Observer episodes are not left out: only the analyzer finds them, after the run.
#[derive(Default)]
struct PathTicks {
    /// The path had link in this run.
    linked: bool,
    measured: u64,
    bad: u64,
    no_link: u64,
}

impl PathTicks {
    /// One sample; `s.state` is the instantaneous state, as recorded.
    fn add(&mut self, s: &Sample) {
        self.linked |= has_link(s.link.carrier, s.state);
        if is_no_link_tick(s.role, s.state, self.linked) {
            self.no_link += 1;
            return;
        }
        self.measured += 1;
        self.bad += u64::from(is_bad(s.state));
    }

    /// `None` for a path without a measured tick.
    fn availability_pct(&self) -> Option<f64> {
        (self.measured > 0).then(|| 100.0 * (1.0 - self.bad as f64 / self.measured as f64))
    }
}

/// Totals for summary.json.
#[derive(Default)]
pub(crate) struct Summary {
    pub(crate) ticks: u64,
    paths: BTreeMap<String, PathTicks>,
    state_s: BTreeMap<String, BTreeMap<String, f64>>,
    /// Seconds of each verdict that the run saw, one entry per verdict. A list, because
    /// [`Verdict`] has no order and no hash; it has only a few values.
    verdict_s: Vec<(Verdict, f64)>,
    transitions: BTreeMap<String, u64>,
}

impl Summary {
    /// One sample of one path: its debounced state, and whether that state just changed.
    pub(crate) fn path_tick(&mut self, s: &Sample, debounced: PathState, changed: bool, period: Duration) {
        self.paths.entry(s.iface.clone()).or_default().add(s);
        if changed {
            *self.transitions.entry(s.iface.clone()).or_default() += 1;
        }
        *self.state_s.entry(s.iface.clone()).or_default().entry(debounced.as_str().to_string()).or_default() += period.as_secs_f64();
    }

    /// The layer verdict of one tick.
    pub(crate) fn verdict_tick(&mut self, v: Verdict, period: Duration) {
        match self.verdict_s.iter_mut().find(|(seen, _)| *seen == v) {
            Some((_, seconds)) => *seconds += period.as_secs_f64(),
            None => self.verdict_s.push((v, period.as_secs_f64())),
        }
    }

    pub(crate) fn to_json(&self, ctx: &Ctx) -> serde_json::Value {
        let uptime_s = (clock::mono_ns().saturating_sub(ctx.started_mono)) as f64 / 1e9;
        self.json(&ctx.live.snapshot(), uptime_s)
    }

    /// The lowest availability of the measured paths: the path that the report shows first.
    /// 0 when no path was measured, as the report says for such a path.
    fn availability_pct(&self) -> f64 {
        self.paths.values().filter_map(PathTicks::availability_pct).min_by(f64::total_cmp).unwrap_or(0.0)
    }

    /// The run measured nothing or almost nothing, over all paths together.
    fn unmeasured(&self) -> bool {
        let sum = |count: fn(&PathTicks) -> u64| self.paths.values().map(count).sum();
        lw_core::verdict::unmeasured(sum(|p| p.measured), sum(|p| p.no_link)).is_some()
    }

    fn json(&self, snap: &LiveSnapshot, uptime_s: f64) -> serde_json::Value {
        // The failing verdict with the most time (`Verdict::names_failure`), for the site plan colour.
        // Without one: all_ok only when some tick was healthy and enough was measured; a session
        // whose verdict was only unknown (no path had link) is not "All OK" in the session list
        // (task 0383 r1 f2), nor is one that measured almost nothing (task 0390).
        // By name: the order of `verdict_seconds`; of two equal times the later name wins.
        let by_name: BTreeMap<&str, (Verdict, f64)> = self.verdict_s.iter().map(|&(v, s)| (v.as_str(), (v, s))).collect();
        let healthy = !self.unmeasured() && self.verdict_s.iter().any(|&(v, _)| v == Verdict::AllOk);
        let worst = by_name
            .values()
            .filter(|(v, _)| v.names_failure())
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(if healthy { Verdict::AllOk } else { Verdict::Unknown }, |&(v, _)| v);
        let verdict_seconds: BTreeMap<&str, f64> = by_name.iter().map(|(&name, &(_, s))| (name, s)).collect();
        serde_json::json!({
            "v": SCHEMA_VERSION,
            "availability_pct": self.availability_pct(),
            "verdict": worst.as_str(),
            "ended": chrono::Utc::now(),
            "session": snap.session.as_ref().map(|s| s.session.clone()),
            "point": snap.session.as_ref().and_then(|s| s.point.clone()),
            "uptime_s": uptime_s,
            "ticks": self.ticks,
            "state_seconds": self.state_s,
            "verdict_seconds": verdict_seconds,
            "transitions": self.transitions,
            "speed": snap.speed.iter().map(|(t, r)| serde_json::json!({"ts": t, "result": r})).collect::<Vec<_>>(),
            "dropped_records": snap.dropped_records,
            "isp_hop": snap.isp_hop,
        })
    }
}
