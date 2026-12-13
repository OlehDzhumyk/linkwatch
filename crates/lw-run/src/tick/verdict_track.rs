//! The live verdict of the tick loop: held over late ticks, its change events and the alert.

use super::*;
use crate::model::StartReadiness;
use crate::model::daily_summary::DailyCanary;
use lw_core::analyze::HOST_NEAR_BEFORE_S;
use lw_core::verdict::canary_health::{self, Facts};

type Time = chrono::DateTime<chrono::Utc>;

/// The facts of the canary health mark that the tick finds in the live state (task 0461): no
/// file is read. Empty until [`VerdictTrack::read_canary`]: the mark is then unknown.
#[derive(Debug, Default, Clone)]
pub(super) struct CanaryInput {
    /// The readiness of the newest start check (`LiveSnapshot::readiness`).
    pub(super) readiness: Option<StartReadiness>,
    /// The times of the recent `HostAlert` events (`LiveSnapshot::events`).
    pub(super) host_alerts: Vec<Time>,
}

/// The live verdict with its one-path fact, its start, the hold and the open alert.
pub(super) struct VerdictTrack {
    live: LiveVerdict,
    since: chrono::DateTime<chrono::Utc>,
    /// The start of the run of failing verdicts that shows now, across layer changes (task
    /// 0362); `None` while the verdict is not failing.
    bad_since: Option<chrono::DateTime<chrono::Utc>>,
    /// A tick of the bad run that shows now had the host stall mark (task 0481 f1): the outage
    /// mark is `host_stalled`, as the daily summary reads it. Cleared when the bad run ends.
    stalled_in_outage: bool,
    hold: OverrunHold,
    /// The proof of the on-time ticks after a host stall (task 0371).
    proof: ProofGate,
    alert: OutageAlert,
    /// `alerts.min_outage_s`: how long a bad verdict lasts before the outage alert.
    min_outage_s: u64,
    /// The facts of the canary health mark for the next step (task 0461).
    canary: CanaryInput,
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
    /// The canary health mark of the tick, for the Now view (task 0461); `None`: unknown.
    pub(super) canary: Option<DailyCanary>,
}

impl VerdictTrack {
    pub(super) fn new(debounce_ticks: u32, min_outage_s: u64, now: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            live: LiveVerdict::new(Verdict::Unknown, false),
            since: now,
            bad_since: None,
            stalled_in_outage: false,
            hold: OverrunHold::new(debounce_ticks),
            proof: ProofGate::new(debounce_ticks, min_outage_s),
            alert: OutageAlert::default(),
            min_outage_s,
            canary: CanaryInput::default(),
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
        self.stalled_in_outage = self.bad_since.is_some() && (self.stalled_in_outage || v.host_stalled);
        let gate = self.proof.gate(self.hold.alert_gate(), v.verdict);
        let (since, c) = (self.outage_since(), &self.canary);
        // The mark of the outage: its readiness, a host alert near it, and a stall in the bad run
        // (task 0481 f1: any stall in the outage, as `Facts::host_stalled` says; the proof gate
        // decides only when the urgent alert may fire, task 0371). The one rule: lw-core.
        let outage = Facts {
            at: since,
            until: at,
            readiness: c.readiness,
            host_stalled: self.stalled_in_outage || gate == AlertGate::HostStalled,
            host_alerts: &c.host_alerts,
        };
        let tick = canary_health::live(&Facts::tick(at, c.readiness, v.host_stalled, &c.host_alerts));
        let fired = self.alert.fire(v, since, gate, at, self.min_outage_s, canary_health::live(&outage));
        let (alert, entry) = fired.map(|f| (f.msg, f.entry)).unzip();
        Step { live: v, change, alert, entry, canary: tick.stored() }
    }

    /// Takes the facts of the canary health mark for the next step.
    pub(super) fn set_canary(&mut self, input: CanaryInput) {
        self.canary = input;
    }

    /// Reads the facts of the canary health mark from the live state, before [`VerdictTrack::step`]
    /// at `at`: the readiness, and the host alerts from [`HOST_NEAR_BEFORE_S`] before the start of
    /// the bad run (the start of the outage of the alert) or before `at` when no run is bad. The
    /// look reads the whole ring (memory, once per tick): an NTP step back puts newer events
    /// before older times, so a stop at the first older one could miss an alert (task 0481 f3).
    pub(super) fn read_canary(&mut self, live: &Live, at: Time) {
        let from = if self.bad_since.is_some() { self.outage_since().min(at) } else { at };
        let from = from - chrono::Duration::seconds(HOST_NEAR_BEFORE_S);
        let input = live.read(|s| CanaryInput {
            readiness: s.readiness,
            host_alerts: s
                .events
                .iter()
                .filter(|e| e.ts >= from && matches!(e.rec, Record::Event(EventKind::HostAlert { alert, .. }) if alert.affects_canary()))
                .map(|e| e.ts)
                .collect(),
        });
        self.set_canary(input);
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
        let (live, since, canary) = (self.live, self.since, step.canary);
        ctx.live.update(|snap| {
            if let Some(entry) = step.entry {
                snap.push_alert(entry);
            }
            snap.canary = canary;
            snap.verdict = Some(live);
            snap.verdict_since = Some(since);
            snap.isp_hop = isp_hop;
        });
    }
}

#[cfg(test)]
#[path = "verdict_track_props.rs"]
mod props;

#[cfg(test)]
#[path = "canary_live_tests.rs"]
mod canary_live_tests;
