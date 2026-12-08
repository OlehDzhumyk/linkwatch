//! The live verdict of the tick loop: held over late ticks, its change events and the alert.

use super::*;

/// The live verdict with its one-path fact, its start, the hold and the open alert.
pub(super) struct VerdictTrack {
    live: LiveVerdict,
    since: chrono::DateTime<chrono::Utc>,
    /// The start of the run of failing verdicts that shows now, across layer changes (task
    /// 0362); `None` while the verdict is not failing.
    bad_since: Option<chrono::DateTime<chrono::Utc>>,
    hold: OverrunHold,
    /// The proof of the on-time ticks after a host stall (task 0371).
    proof: ProofGate,
    alert: OutageAlert,
    /// `alerts.min_outage_s`: how long a bad verdict lasts before the outage alert.
    min_outage_s: u64,
}

/// What one tick makes of the live verdict ([`VerdictTrack::step`]).
pub(super) struct Step {
    /// The live verdict after the tick.
    pub(super) live: LiveVerdict,
    /// The layer changed: the old layer and how long it lasted.
    pub(super) change: Option<(Verdict, chrono::TimeDelta)>,
    /// The outage alert or its recovery that this tick sends.
    pub(super) alert: Option<notify::AlertMsg>,
    /// The same alert in every language, for the web UI (task 0420).
    pub(super) entry: Option<lw_live::AlertEntry>,
}

impl VerdictTrack {
    pub(super) fn new(debounce_ticks: u32, min_outage_s: u64, now: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            live: LiveVerdict::new(Verdict::Unknown, false),
            since: now,
            bad_since: None,
            hold: OverrunHold::new(debounce_ticks),
            proof: ProofGate::new(debounce_ticks, min_outage_s),
            alert: OutageAlert::default(),
            min_outage_s,
        }
    }

    /// The outage alert text in `lang` (`[alerts] lang`, task 0420).
    pub(super) fn with_lang(mut self, lang: lw_core::verdict::text::Lang) -> Self {
        self.alert = OutageAlert::new(lang);
        self
    }

    /// One tick: the hold, the live verdict and its start, then the alert. The only place of
    /// this order; the tick loop and the test harnesses call it. The verdict and its one-path
    /// fact are held together over late ticks, and the stall mark of the tick goes with them: the
    /// alert here, the headline, the advisor and the web read the same value (ADR 0010 rule 3,
    /// tasks 0317, 0364). `on_time` is the verdict of the on-time states ([`TickPaths::on_time`]):
    /// after a host stall the urgent alert needs its proof ([`ProofGate::gate`], task 0371).
    pub(super) fn step(
        &mut self,
        of_tick: LiveVerdict,
        on_time: Verdict,
        late: Late,
        class: TickClass,
        at: chrono::DateTime<chrono::Utc>,
    ) -> Step {
        self.proof.step(late.host_late(), class, on_time, at);
        let mut v = self.hold.verdict(self.live, of_tick, late, class, at);
        // Task 0364 rule 1: the mark of this tick travels with the verdict. The hold never reads
        // it; a mark change is no verdict change (only `.verdict` is compared below).
        v.host_stalled = self.hold.host_stalled();
        let change = (v.verdict != self.live.verdict).then(|| (self.live.verdict, at - self.since));
        if change.is_some() {
            self.since = at;
        }
        self.live = v;
        self.bad_since = if v.failing() { Some(self.bad_since.unwrap_or(at)) } else { None };
        let gate = self.proof.gate(self.hold.alert_gate(), v.verdict);
        let fired = self.alert.fire(v, self.outage_since(), gate, at, self.min_outage_s);
        let (alert, entry) = fired.map(|f| (f.msg, f.entry)).unzip();
        Step { live: v, change, alert, entry }
    }

    /// The start of the outage time for the alert ([`OverrunHold::outage_since`]): the start of
    /// the bad run, not of its current layer. An outage whose layer changes every few seconds
    /// still lasts `min_outage_s` (task 0362).
    pub(super) fn outage_since(&self) -> chrono::DateTime<chrono::Utc> {
        self.hold.outage_since(self.bad_since.unwrap_or(self.since))
    }

    /// The live verdict can come from a host stall ([`OverrunHold::host_stalled`]).
    #[cfg(test)]
    pub(super) fn host_stalled(&self) -> bool {
        self.hold.host_stalled()
    }

    /// The outage alert that the last tick may send ([`OverrunHold::alert_gate`]).
    #[cfg(test)]
    pub(super) fn alert_gate(&self) -> AlertGate {
        self.hold.alert_gate()
    }

    /// The hold keeps a held layer with the mark ([`OverrunHold::pinned`]).
    #[cfg(test)]
    pub(super) fn pinned(&self) -> bool {
        self.hold.pinned()
    }

    /// Makes the result of [`VerdictTrack::step`] public: the verdict-change event, the alert to
    /// ntfy (when alerts are on; its cooldown can drop it), the alert that the run decided to the
    /// live state for the web (always: its own channel, task 0420), and the verdict, its start
    /// and the ISP hop live.
    pub(super) fn publish(&self, ctx: &Ctx, step: Step, isp_hop: Option<Ipv4Addr>) {
        if let Some((from, lasted)) = step.change {
            emit_verdict_change(ctx, from, step.live, lasted);
        }
        if let (Some(tx), Some(msg)) = (&ctx.notifier, step.alert) {
            tx.send(msg);
        }
        let (live, since) = (self.live, self.since);
        ctx.live.update(|snap| {
            if let Some(entry) = step.entry {
                snap.push_alert(entry);
            }
            snap.verdict = Some(live);
            snap.verdict_since = Some(since);
            snap.isp_hop = isp_hop;
        });
    }
}

#[cfg(test)]
#[path = "verdict_track_props.rs"]
mod props;
