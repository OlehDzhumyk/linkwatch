//! The outage alert that follows the live verdict, and the gate the hold gives it.

use super::*;

/// Which outage alert the last tick may send ([`OverrunHold::alert_gate`]). The recovery message
/// has no gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AlertGate {
    /// The verdict can come from a host stall ([`OverrunHold::host_stalled`]): the alert names
    /// the host, not the network.
    HostStalled,
    /// The tick was on time, its class was evidence ([`TickClass::Evidence`]) and no settle
    /// window was open after it: the urgent alert may go.
    Network,
    /// A late tick, a tick of our own activity, a good tick or a tick in a settle window: no
    /// outage alert goes (task 0343 D2). A late or own tick never sends the urgent alert.
    Closed,
}

/// The outage alert. When the host ran late ([`AlertGate::HostStalled`]), the alert names the
/// host, not the network, and has its own key: the urgent alert that can follow it is not held
/// back by its cooldown. A layer of one path says that the router itself is not excluded
/// (ADR 0010).
fn outage_msg(live: LiveVerdict, min_outage_s: u64, host_stalled: bool) -> notify::AlertMsg {
    let v_str = live.verdict.as_str();
    if host_stalled {
        return notify::AlertMsg {
            key: format!("outage:{v_str}:host_stalled"),
            title: format!("linkwatch: measuring host stalled ({v_str}, not confirmed as a network fault)"),
            body: format!(
                "Verdict {v_str} persisted for >= {min_outage_s} s while the measuring host was stalled: its ticks \
                 started late or ran long (a probe answer came later than the probe timeout). \
                 The probes can have timed out on the host, not on the network."
            ),
            urgent: false,
        };
    }
    notify::AlertMsg {
        key: format!("outage:{v_str}"),
        title: format!("linkwatch outage: {v_str}"),
        body: if live.router_not_excluded() {
            format!("Verdict {v_str} persisted for >= {min_outage_s} s. {}", lw_core::verdict::ROUTER_NOT_EXCLUDED)
        } else {
            format!("Verdict {v_str} persisted for >= {min_outage_s} s")
        },
        urgent: true,
    }
}

/// The outage alert that is still open (sent, no recovery yet).
#[derive(Default)]
pub(super) struct OutageAlert {
    sent_for: Option<Verdict>,
    /// The open alert named a host stall. An outage that goes on after the stall mark cleared
    /// still gets the urgent alert.
    as_stall: bool,
}

impl OutageAlert {
    /// Sends the outage alert once a bad verdict lasted `min_outage_s` since `since`
    /// ([`OverrunHold::outage_since`]) and the gate lets it go, and the recovery message when the
    /// paths are healthy again.
    pub(super) fn on_verdict(
        &mut self,
        tx: &notify::Notifier,
        live: LiveVerdict,
        since: chrono::DateTime<chrono::Utc>,
        gate: AlertGate,
        at: chrono::DateTime<chrono::Utc>,
        min_outage_s: u64,
    ) {
        if let Some(msg) = self.decide(live, since, gate, at, min_outage_s) {
            tx.send(msg);
        }
    }

    pub(super) fn decide(
        &mut self,
        live: LiveVerdict,
        since: chrono::DateTime<chrono::Utc>,
        gate: AlertGate,
        at: chrono::DateTime<chrono::Utc>,
        min_outage_s: u64,
    ) -> Option<notify::AlertMsg> {
        let verdict = live.verdict;
        let host_stalled = gate == AlertGate::HostStalled;
        // Every verdict but these names a failure. SinglePath is only returned when the single
        // comparable path is failing.
        let is_bad = !matches!(verdict, Verdict::AllOk | Verdict::Unknown);
        let open = self.sent_for.is_some() && !(self.as_stall && !host_stalled);
        let long = (at - since).num_seconds() >= min_outage_s as i64;
        if is_bad && !open && long && gate != AlertGate::Closed {
            self.sent_for = Some(verdict);
            self.as_stall = host_stalled;
            return Some(outage_msg(live, min_outage_s, host_stalled));
        }
        if verdict != Verdict::AllOk {
            return None;
        }
        let prev = self.sent_for.take()?;
        Some(notify::AlertMsg {
            key: "outage:recovery".into(),
            title: "linkwatch recovered: all_ok".into(),
            body: format!("Recovered from {}", prev.as_str()),
            urgent: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration};

    #[test]
    fn a_live_layer_of_one_path_says_that_the_router_is_not_excluded() {
        // Task 0300 (ADR 0010): the alert of one path has the caveat of the headline.
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default();
        let caveat = lw_core::verdict::ROUTER_NOT_EXCLUDED;
        let rows = [
            (Verdict::LineProblem, true, true),
            (Verdict::Dns, true, true),
            (Verdict::LineProblem, false, false),
            (Verdict::SinglePath, true, false),
            (Verdict::WifiProblem, true, false),
        ];
        for (verdict, one_path, says) in rows {
            let live = LiveVerdict { verdict, one_path };
            let msg = OutageAlert::default().decide(live, t0, AlertGate::Network, t0 + Duration::seconds(60), 30).expect("an outage alert");
            assert_eq!(msg.body.ends_with(caveat), says, "{live:?}: {}", msg.body);
        }
    }

    /// Task 0343 D2: a closed gate sends no outage alert, but the recovery still goes.
    #[test]
    fn a_closed_gate_sends_no_outage_alert_and_keeps_the_recovery() {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default();
        let rp = LiveVerdict { verdict: Verdict::RouterProblem, one_path: false };
        let ok = LiveVerdict { verdict: Verdict::AllOk, one_path: false };
        let mut alert = OutageAlert::default();
        assert!(alert.decide(rp, t0, AlertGate::Closed, t0 + Duration::seconds(60), 10).is_none());
        let sent = alert.decide(rp, t0, AlertGate::Network, t0 + Duration::seconds(61), 10).expect("the urgent alert");
        assert!(sent.urgent);
        let rec = alert.decide(ok, t0, AlertGate::Closed, t0 + Duration::seconds(62), 10).expect("the recovery");
        assert_eq!(rec.key, "outage:recovery");
    }
}
