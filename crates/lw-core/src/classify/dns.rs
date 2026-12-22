//! The DNS memory of one interface: which DNS result the classifier sees at each tick.
//!
//! DNS runs less often than ticks, so the classifier gets the latest result. The memory is a
//! part of [`super::PathClassifier`], so the live loop (`run/tick.rs`) and the replay
//! (`analyze/reclassify.rs`) apply the same rules.

use super::{carrier_of, internet_answered, limits};
use crate::model::{DnsClass, ProbeResult, Sample};

/// The failures in a row of one server class (or of the queries without a class).
#[derive(Debug, Default, Clone)]
struct Streak {
    fails: u32,
    /// The latest failure of the streak.
    last_fail: Option<ProbeResult>,
}

/// Latest DNS result of one interface and the count of failures in a row, overall and per server
/// class (task 0224). It lives as long as its classifier: one run.
#[derive(Debug, Default, Clone)]
pub(super) struct DnsMemory {
    last: Option<ProbeResult>,
    fails: u32,
    /// Per class: none (sessions before task 0224), router, provider, public.
    by_class: [Streak; 4],
    /// A query with a server class came in this run (task 0224): the rules of review r1 f3 apply.
    /// A session before task 0224 never sets it, so its states do not change.
    classed: bool,
}

/// The query of `s` is DNS evidence: the host uses its server for its own names (a provider
/// server, or a router that the lease names), or it has no class (a session before task 0224). A
/// public server or a gateway that the lease does not name is for comparison only: it never makes
/// `dns_down` (review r1 f1); the episode still counts it for the cause.
fn is_evidence(s: &Sample) -> bool {
    match s.dns_class {
        None => true,
        Some(DnsClass::Public) => false,
        // A router query needs the flag: a build before it did not know the lease (review r2 f5).
        Some(DnsClass::Router) => s.dns_used == Some(true),
        Some(DnsClass::Provider) => s.dns_used != Some(false),
    }
}

/// The internet failed in the tick `s` (no ICMP and no TCP answer, with probes sent): a lower
/// layer is down, so DNS failures are no DNS evidence.
pub fn internet_down(s: &Sample) -> bool {
    let probed = s.net.of > 0 || s.tcp.is_some();
    probed && !internet_answered(s)
}

fn slot(class: Option<DnsClass>) -> usize {
    match class {
        None => 0,
        Some(DnsClass::Router) => 1,
        Some(DnsClass::Provider) => 2,
        Some(DnsClass::Public) => 3,
    }
}

impl DnsMemory {
    /// Records the DNS result of the tick `s` (`s.dns` is `None` when no query ran).
    /// `discounted` says that the tick is no network evidence ([`super::discounted`]): the monitor
    /// itself was active in it (speed test, Wi-Fi scan or the scan tail), or the host was late
    /// (overrun, or the tick right after a long tick). Call it on every tick of the interface, in
    /// time order.
    ///
    /// - A query lost during our own activity is our own doing: it does not count. A query lost
    ///   in a late tick can have timed out on the stalled host: it does not count either (tasks
    ///   0340, 0357). A good answer always counts.
    /// - Without carrier the memory is cleared: a stale result must not survive a link loss. A
    ///   link that nobody read is no link loss, so it clears nothing.
    /// - Only a query that [`is_evidence`] says counts. A comparison query changes nothing.
    /// - With classed queries, a tick with the internet down clears the streaks: after the
    ///   internet recovers, a class that was not asked again leaves no `dns_down` tail (review r1
    ///   f3). A session before task 0224 keeps the old rule.
    pub(super) fn record(&mut self, s: &Sample, discounted: bool) {
        self.classed |= s.dns_class.is_some();
        if self.classed && internet_down(s) {
            *self = Self { classed: true, ..Self::default() };
        } else if let Some(d) = s.dns.as_ref().filter(|d| (d.ok || !discounted) && is_evidence(s)) {
            self.fails = if d.ok { 0 } else { self.fails + 1 };
            let c = &mut self.by_class[slot(s.dns_class)];
            *c = if d.ok { Streak::default() } else { Streak { fails: c.fails + 1, last_fail: Some(d.clone()) } };
            self.last = Some(d.clone());
        }
        if carrier_of(s) == Some(false) {
            *self = Self::default();
        }
    }

    /// The DNS input of the classifier: a failure counts only from the
    /// [`limits::DNS_FAILS_TO_COUNT`]-th failure in a row, of all queries (the rule before task
    /// 0224) or of one server class. A class that failed so often stays a failure until that class
    /// answers, while the other classes answer: the paths ask the classes in turn, so one failing
    /// class alone never fails twice in a row overall (scenario 2 of task 0224). Else the latest
    /// result, and nothing after a single failure.
    pub(super) fn for_state(&self) -> Option<&ProbeResult> {
        if let Some(c) = self.by_class.iter().find(|c| c.fails >= limits::DNS_FAILS_TO_COUNT) {
            return c.last_fail.as_ref();
        }
        match &self.last {
            Some(d) if !d.ok && self.fails < limits::DNS_FAILS_TO_COUNT => None,
            other => other.as_ref(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{IfaceRole, LinkState, MultiResult, PathState};

    fn fail() -> ProbeResult {
        ProbeResult::fail("timeout")
    }

    /// Records one tick: its DNS result, our own activity, and the carrier. `late` marks the
    /// next ticks late (`Sample::overrun`).
    struct Feed {
        m: DnsMemory,
        late: bool,
    }

    impl Feed {
        fn new() -> Self {
            Self { m: DnsMemory::default(), late: false }
        }

        fn tick(&mut self, dns: Option<ProbeResult>, own_activity: bool, carrier: bool) -> &DnsMemory {
            let s = Sample {
                v6: Default::default(),
                iface: "wlo1".into(),
                role: IfaceRole::Wifi,
                link: Some(LinkState { carrier, ..LinkState::default() }),
                gw: None,
                isp: None,
                net: MultiResult::default(),
                tcp: None,
                dns,
                rx_delta: Some(0),
                tx_delta: Some(0),
                state: PathState::Ok,
                speedtest_active: false,
                scan_active: false,
                scan_external: None,
                overrun: self.late,
                t: None,
                freq_mhz: None,
                dns_class: None,
                dns_answer: None,
                dns_used: None,
                pkt_delta: None,
            };
            self.m.record(&s, super::super::discounted(own_activity, self.late));
            &self.m
        }
    }

    #[test]
    fn fs_a06_one_failure_is_not_counted_two_in_a_row_are() {
        let mut f = Feed::new();
        assert!(f.tick(Some(ProbeResult::ok(5.0)), false, true).for_state().is_some_and(|d| d.ok));
        assert!(f.tick(Some(fail()), false, true).for_state().is_none(), "one failure hides the result");
        assert!(f.tick(None, false, true).for_state().is_none(), "ticks without a query change nothing");
        assert!(f.tick(Some(fail()), false, true).for_state().is_some_and(|d| !d.ok), "the second failure counts");
        assert!(f.tick(Some(ProbeResult::ok(5.0)), false, true).for_state().is_some_and(|d| d.ok), "an answer resets the streak");
    }

    /// Our own activity and a late tick (task 0340) hide a lost query, not an answer. Control: the
    /// same two losses on time and without our activity count.
    #[test]
    fn own_activity_or_a_late_tick_hides_a_loss_but_not_an_answer() {
        for (name, own, late, counted) in [("own", true, false, false), ("late", false, true, false), ("control", false, false, true)] {
            let mut f = Feed::new();
            f.late = late;
            f.tick(Some(fail()), own, true);
            assert_eq!(f.tick(Some(fail()), own, true).for_state().is_some_and(|d| !d.ok), counted, "{name}");
            assert!(f.tick(Some(ProbeResult::ok(5.0)), own, true).for_state().is_some_and(|d| d.ok), "{name}");
        }
    }

    #[test]
    fn lost_carrier_clears_the_memory() {
        let mut f = Feed::new();
        f.tick(Some(fail()), false, true);
        f.tick(Some(fail()), false, true);
        assert!(f.tick(None, false, false).for_state().is_none());
        assert!(f.tick(Some(fail()), false, true).for_state().is_none(), "the streak starts again after the link returns");
    }
}
