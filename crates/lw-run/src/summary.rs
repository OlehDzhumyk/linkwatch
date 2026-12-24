//! Totals of one run of a session: what `summary.json` says when the session closes.
//!
//! `availability_pct` follows the rule of the report, from its one place
//! (`lw_core::analyze::availability`, tasks 0192, 0261): the session list shows it when the web
//! has not built the report of the session (docs/ARCHITECTURE.md §3.2). Without a measured path it
//! is null, never 0 (task 0297 item 1). So does the verdict of a run that measured too little to be
//! called healthy (`lw_core::verdict::unmeasured`, task 0390). Which ticks are measured is the one
//! rule `lw_core::classify::tick_class` (task 0470): `coverage`, `measured_pct` and `no_link_s` say
//! how much of the run was not measured, also the time inside the run with no tick (a host suspend),
//! so no list shows the availability without it.

use super::Ctx;
use crate::clock;
use crate::live::LiveSnapshot;
use crate::model::*;
use lw_core::analyze::Coverage;
use lw_core::analyze::availability::{self, PathTicks};
use lw_core::classify::{Moment, carrier_of};
use lw_core::verdict::Seen;
use std::collections::BTreeMap;
use std::time::Duration;

mod path_time;
#[cfg(test)]
mod tests;

use path_time::PathTime;

/// One path of the run.
#[derive(Default)]
struct RunPath {
    role: Option<IfaceRole>,
    ticks: PathTicks,
}

/// Totals for summary.json.
#[derive(Default)]
pub(crate) struct Summary {
    pub(crate) ticks: u64,
    paths: BTreeMap<String, RunPath>,
    /// The time of each path in this run, by the class that [`PathTicks`] gives each tick.
    time: BTreeMap<String, PathTime>,
    state_s: BTreeMap<String, BTreeMap<String, f64>>,
    /// Seconds of each verdict that the run saw, one entry per verdict. A list, because
    /// [`Verdict`] has no order and no hash; it has only a few values.
    verdict_s: Vec<(Verdict, f64)>,
    transitions: BTreeMap<String, u64>,
}

impl Summary {
    /// One sample of one path in the tick at `now`: its debounced state, and whether that state just changed.
    pub(crate) fn path_tick(&mut self, s: &Sample, debounced: PathState, changed: bool, now: impl Into<Moment>, period: Duration) {
        // The instantaneous state, as recorded: every bad tick counts, also one that the debounce hides.
        let path = self.paths.entry(s.iface.clone()).or_default();
        path.role = Some(s.role);
        let p = &mut path.ticks;
        let before = *p;
        p.add(s.role, carrier_of(s), s.state);
        self.time.entry(s.iface.clone()).or_default().add(&before, p, now.into(), period);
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

    /// The lowest availability of the measured paths (`availability::lowest`); `None` when no path
    /// was measured. Observer episodes are not left out: only the analyzer finds them.
    fn availability_pct(&self) -> Option<f64> {
        availability::lowest(self.paths.values().map(|p| p.ticks.pct()))
    }

    /// The path that `availability_pct` names: the measured path with the lowest availability, and of
    /// equal paths the Wi-Fi path, as the report has it (`availability::lowest_first`).
    fn lowest_path(&self) -> Option<&str> {
        let measured = self.paths.iter().filter_map(|(name, p)| Some((name, (p.ticks.pct()?, p.role))));
        measured.min_by(|a, b| availability::lowest_first(a.1, b.1)).map(|(name, _)| name.as_str())
    }

    /// The coverage of [`Self::lowest_path`] in this run (`analyze::Coverage`); `None` when no path
    /// was measured.
    fn coverage(&self) -> Option<Coverage> {
        let name = self.lowest_path()?;
        Some(self.time.get(name).map_or_else(Coverage::default, PathTime::coverage))
    }

    /// Seconds without link or address of each path that had such a tick.
    fn no_link_s(&self) -> BTreeMap<&str, f64> {
        self.time.iter().filter(|(_, t)| t.parts[1] > 0.0).map(|(k, t)| (k.as_str(), t.parts[1])).collect()
    }

    /// The run measured nothing or almost nothing, even on its best path.
    fn unmeasured(&self) -> bool {
        let seen = |t: PathTicks| Seen { measured: t.measured, no_link: t.no_link, no_result: t.no_result };
        lw_core::verdict::unmeasured(self.paths.values().map(|p| seen(p.ticks))).is_some()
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
        let mut summary = serde_json::json!({
            "v": SCHEMA_VERSION,
            "availability_pct": self.availability_pct(),
            "measured_pct": self.coverage().map(|c| c.measured_pct()),
            "not_measured_s": self.coverage().map(|c| c.not_measured_s()),
            "coverage": self.coverage(),
            "no_link_s": self.no_link_s(),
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
            "isp_hop": snap.isp_hop,
        });
        crate::model::verdict_stored::summary_to_stored(&mut summary);
        summary
    }
}
