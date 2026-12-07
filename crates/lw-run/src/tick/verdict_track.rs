//! The live verdict of the tick loop: held over late ticks, its change events and the alert.

use super::*;

/// The live verdict with its one-path fact, its start, the hold and the open alert.
pub(super) struct VerdictTrack {
    live: LiveVerdict,
    since: chrono::DateTime<chrono::Utc>,
    hold: OverrunHold,
    alert: OutageAlert,
}

impl VerdictTrack {
    pub(super) fn new(debounce_ticks: u32, now: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            live: LiveVerdict { verdict: Verdict::Unknown, one_path: false },
            since: now,
            hold: OverrunHold::new(debounce_ticks),
            alert: OutageAlert::default(),
        }
    }

    /// The verdict after this tick. The verdict and its one-path fact are held together over
    /// late ticks: the alert here, the headline, the advisor and the web read the same pair
    /// (ADR 0010 rule 3, task 0317).
    pub(super) fn held(&mut self, of_tick: LiveVerdict, late: Late, class: TickClass, at: chrono::DateTime<chrono::Utc>) -> LiveVerdict {
        self.hold.verdict(self.live, of_tick, late, class, at)
    }

    /// Makes `v` the live verdict; a change of its layer is an event.
    pub(super) fn take(&mut self, ctx: &Ctx, v: LiveVerdict, at: chrono::DateTime<chrono::Utc>) {
        if v.verdict != self.live.verdict {
            emit_verdict_change(ctx, self.live.verdict, v.verdict, at - self.since);
            self.since = at;
        }
        self.live = v;
    }

    /// Sends the outage alert or its recovery, when alerts are on.
    pub(super) fn alert(&mut self, ctx: &Ctx, at: chrono::DateTime<chrono::Utc>) {
        if let Some(tx) = &ctx.notifier {
            let since = self.hold.outage_since(self.since);
            self.alert.on_verdict(tx, self.live, since, self.hold.alert_gate(), at, ctx.cfg.alerts.min_outage_s);
        }
    }

    /// Shows the verdict, its start and the ISP hop live.
    pub(super) fn show(&self, ctx: &Ctx, isp_hop: Option<Ipv4Addr>) {
        let (live, since) = (self.live, self.since);
        ctx.live.update(|snap| {
            snap.verdict = Some(live);
            snap.verdict_since = Some(since);
            snap.isp_hop = isp_hop;
        });
    }
}
