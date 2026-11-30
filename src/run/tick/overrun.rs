//! The live verdict over late ticks (`OverrunHold`) and the outage alert that follows it.

use super::*;

/// The live verdict over late ticks.
///
/// A tick that started late (`overrun`: CPU or disk stall, a slow host) has probes that timed out
/// because the measuring host was slow, not because the network failed. The verdict of such a
/// tick is not used: it would show a network fault in the live status, in the verdict-change
/// events and in the alerts, and the report headline would follow it. The held verdict stays.
///
/// The hold ends after [`classify::limits::MAX_HELD_OVERRUN_TICKS`] late ticks in a row. On an
/// overloaded host every tick is late, and a real outage must not stay hidden. A verdict taken
/// from a late tick after the hold is marked (`host_stalled`): the alert must not blame the
/// network for what can be a host stall. A tick on time clears the mark: an outage that goes on
/// over ticks on time is a network outage, whatever the host did when it started.
#[derive(Default)]
pub(super) struct OverrunHold {
    late_in_row: u32,
    /// The current verdict was taken on a late tick after the hold ended, and no tick on time came since.
    stalled: bool,
}

impl OverrunHold {
    pub(super) fn verdict(&mut self, held: Verdict, of_tick: Verdict, overrun: bool) -> Verdict {
        let (v, past_hold) = if !overrun {
            self.late_in_row = 0;
            (of_tick, false)
        } else if self.late_in_row < classify::limits::MAX_HELD_OVERRUN_TICKS {
            self.late_in_row += 1;
            (held, false)
        } else {
            (of_tick, true)
        };
        self.stalled = past_hold || (overrun && v == held && self.stalled);
        v
    }

    /// True when the current verdict was seen on a late tick after the hold ended.
    pub(super) fn host_stalled(&self) -> bool {
        self.stalled
    }
}

/// The outage alert. When the host ran late, the alert names the host, not the network.
fn outage_msg(verdict: Verdict, min_outage_s: u64, host_stalled: bool) -> notify::AlertMsg {
    let v_str = verdict.as_str();
    if host_stalled {
        return notify::AlertMsg {
            key: format!("outage:{v_str}"),
            title: format!("linkwatch: measuring host stalled ({v_str}, not confirmed as a network fault)"),
            body: format!(
                "Verdict {v_str} persisted for >= {min_outage_s} s while the measuring host started its ticks late. \
                 The probes can have timed out on the host, not on the network."
            ),
            urgent: false,
        };
    }
    notify::AlertMsg {
        key: format!("outage:{v_str}"),
        title: format!("linkwatch outage: {v_str}"),
        body: format!("Verdict {v_str} persisted for >= {min_outage_s} s"),
        urgent: true,
    }
}

/// Sends the outage alert once a bad verdict lasted `min_outage_s`, and the recovery message when
/// the paths are healthy again. `alert_sent_for` is the verdict of the outage alert still open.
/// `host_stalled`: the measuring host ran late during this verdict (`OverrunHold::host_stalled`).
pub(super) fn alert_on_verdict(
    tx: &notify::Notifier,
    verdict: Verdict,
    verdict_since: chrono::DateTime<chrono::Utc>,
    host_stalled: bool,
    at: chrono::DateTime<chrono::Utc>,
    min_outage_s: u64,
    alert_sent_for: &mut Option<Verdict>,
) {
    // Every verdict but these names a failure. SinglePath is only returned when the single
    // comparable path is failing.
    let is_bad = !matches!(verdict, Verdict::AllOk | Verdict::Unknown);
    if is_bad && alert_sent_for.is_none() && (at - verdict_since).num_seconds() >= min_outage_s as i64 {
        tx.send(outage_msg(verdict, min_outage_s, host_stalled));
        *alert_sent_for = Some(verdict);
    } else if verdict == Verdict::AllOk
        && let Some(prev) = alert_sent_for.take()
    {
        tx.send(notify::AlertMsg {
            key: "outage:recovery".into(),
            title: "linkwatch recovered: all_ok".into(),
            body: format!("Recovered from {}", prev.as_str()),
            urgent: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_tick_does_not_change_the_live_verdict() {
        // The host stalled: every probe of this tick timed out and the paths look dead.
        let stalled = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::LanDown)], true);
        assert_eq!(stalled, Verdict::RouterProblem);
        assert_eq!(OverrunHold::default().verdict(Verdict::AllOk, stalled, true), Verdict::AllOk, "late tick: the held verdict stays");
        assert_eq!(OverrunHold::default().verdict(Verdict::Unknown, stalled, true), Verdict::Unknown, "also before the first verdict");
        assert_eq!(
            OverrunHold::default().verdict(Verdict::AllOk, stalled, false),
            Verdict::RouterProblem,
            "on time: the verdict of the tick"
        );
    }

    #[test]
    fn an_outage_is_not_hidden_when_every_tick_is_late() {
        let limit = classify::limits::MAX_HELD_OVERRUN_TICKS;
        let mut hold = OverrunHold::default();
        for i in 0..limit {
            assert_eq!(hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true), Verdict::AllOk, "late tick {i}: held");
        }
        assert_eq!(
            hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true),
            Verdict::RouterProblem,
            "too many late ticks: the tick's verdict"
        );
        // A tick on time starts the count again.
        assert_eq!(hold.verdict(Verdict::AllOk, Verdict::AllOk, false), Verdict::AllOk);
        assert_eq!(hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true), Verdict::AllOk, "held again after a tick on time");
    }

    #[test]
    fn an_outage_alerts_as_a_host_stall_only_while_every_tick_is_late() {
        let limit = classify::limits::MAX_HELD_OVERRUN_TICKS;
        let mut hold = OverrunHold::default();
        for _ in 0..limit {
            hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true);
            assert!(!hold.host_stalled(), "held ticks keep the old verdict: nothing to mark");
        }
        let v = hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true);
        assert_eq!(v, Verdict::RouterProblem);
        assert!(hold.host_stalled(), "the verdict came from a late tick after the hold");
        // The host is still late: the outage is not confirmed, the alert names the host.
        assert_eq!(hold.verdict(v, Verdict::RouterProblem, true), Verdict::RouterProblem);
        let msg = outage_msg(v, 60, hold.host_stalled());
        assert!(msg.title.contains("host stalled") && msg.title.contains("not confirmed"), "{}", msg.title);
        assert!(!msg.urgent, "a host stall is not an urgent network outage");
        // The host recovers and the outage goes on over ticks on time: it is a network outage.
        assert_eq!(hold.verdict(v, Verdict::RouterProblem, false), Verdict::RouterProblem);
        assert!(!hold.host_stalled(), "a tick on time with the same verdict clears the mark");
        let msg = outage_msg(v, 60, hold.host_stalled());
        assert_eq!(msg.title, "linkwatch outage: router_problem");
        assert!(msg.urgent);
        // A late tick after that is held again: the mark does not come back.
        assert_eq!(hold.verdict(v, Verdict::RouterProblem, true), Verdict::RouterProblem);
        assert!(!hold.host_stalled());
    }
}
