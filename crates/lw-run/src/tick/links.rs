//! The link state, kernel index and traffic counters of every interface, read once per tick, and
//! the events of their changes.

use super::*;
use lw_sense::counters::Counters;

/// Reads the kernel index of an interface (`link::ifindex_sysfs`; a fake one in tests).
type IfindexReader = Box<dyn Fn(&str) -> link::IfaceIndex + Send>;
/// Reads the link state of an interface, with the IPv6 part when the flag is true
/// (`link::read_with`; a fake one in tests).
type LinkReader = Box<dyn Fn(&str, bool) -> Option<LinkState> + Send>;

/// What the last ticks read of every interface.
pub(super) struct LinkTrack {
    /// The last link that was read. A tick without a read link leaves it.
    links: HashMap<String, LinkState>,
    counters: HashMap<String, Counters>,
    ifindex: link::IfindexWatch,
    ifindex_of: IfindexReader,
    link_of: LinkReader,
}

impl Default for LinkTrack {
    fn default() -> Self {
        Self::with_reader(Box::new(link::ifindex_sysfs))
    }
}

impl LinkTrack {
    fn with_reader(ifindex_of: IfindexReader) -> Self {
        let link_of = Box::new(link::read_with);
        Self { links: HashMap::new(), counters: HashMap::new(), ifindex: link::IfindexWatch::default(), ifindex_of, link_of }
    }

    /// A track that reads the link states through `link_of` (task 0462: a hot-added path with
    /// IPv6, which the test host does not have).
    #[cfg(test)]
    pub(super) fn with_link_reader(link_of: LinkReader) -> Self {
        Self { link_of, ..Self::default() }
    }

    /// The `DriverReset` alert of `iface` in this tick, if any (`link::IfindexWatch`).
    fn driver_reset(&mut self, iface: &str) -> Option<EventKind> {
        self.ifindex.observe(iface, (self.ifindex_of)(iface))
    }

    /// Reads the link state and the traffic since the last tick of `iface`. Emits a `LinkChange`
    /// event when the link state changed, and a `DriverReset` alert when the interface went away or
    /// the kernel index changed: both carry the time of this tick. Under `[targets] ipv6 = "off"`
    /// the IPv6 part is not read and not stored (ADR 0012 rule 5; review 0462 r1 f2).
    ///
    /// `None`: nobody read the link in this tick. That is no change of the link: the next link that is
    /// read is compared with the last one that was read. An event to or from an unread link would be
    /// a false carrier loss (docs/design/platform-signals.md 5.1 rule 6).
    pub(super) fn read(&mut self, ctx: &Ctx, iface: &str) -> (Option<LinkState>, Traffic) {
        if let Some(reset) = self.driver_reset(iface) {
            ctx.emit(reset);
        }
        let v6 = ctx.cfg.targets.ipv6 != lw_sense::probe::v6::Ipv6Mode::Off;
        let mut link = (self.link_of)(iface, v6);
        if let Some(l) = &mut link {
            if !v6 {
                l.v6 = Default::default();
            }
            if let Some(prev) = self.links.get(iface)
                && link_key(prev) != link_key(l)
            {
                ctx.emit(EventKind::LinkChange { iface: iface.to_string(), from: prev.clone(), to: l.clone() });
            }
            self.links.insert(iface.to_string(), l.clone());
        }
        let counters = Counters::read(iface);
        let traffic = counters.since(self.counters.insert(iface.to_string(), counters));
        (link, traffic)
    }
}

#[cfg(test)]
#[path = "../tests/fs_a14_link_change.rs"]
mod fs_a14_link_change;

#[cfg(test)]
#[path = "../tests/fs_e06_replug.rs"]
mod fs_e06_replug;

#[cfg(test)]
mod tests {
    use super::*;
    use analyze::attribution::Attribution;
    use link::{IfaceIndex, IfindexWatch};

    type Wall = chrono::DateTime<chrono::Utc>;

    fn sample(iface: &str, role: IfaceRole, state: PathState) -> Sample {
        let bad = classify::is_bad(state);
        Sample {
            v6: Default::default(),
            iface: iface.into(),
            role,
            link: Some(LinkState { present: true, up: true, carrier: true, ..LinkState::default() }),
            gw: Some(if bad { ProbeResult::fail("timeout") } else { ProbeResult::ok(3.0) }),
            isp: None,
            net: MultiResult { ok: if bad { 0 } else { 3 }, of: 3, rtt_ms: Some(15.0), host_ms: None },
            tcp: None,
            dns: None,
            rx_delta: Some(0),
            tx_delta: Some(0),
            state,
            speedtest_active: false,
            overrun: false,
            scan_active: false,
            scan_external: None,
            t: None,
            freq_mhz: None,
            dns_class: None,
            dns_answer: None,
            dns_used: None,
            pkt_delta: None,
        }
    }

    /// The finding of the one episode, and the times of the driver resets: Wi-Fi `wlo1` fails in
    /// the seconds `bad`, Ethernet `eth0` stays fine. `resets` gives the time of each reset alert.
    fn finding(bad: std::ops::Range<i64>, resets: impl Fn(&mut IfindexWatch, i64) -> Option<EventKind>) -> (Vec<Attribution>, Vec<i64>) {
        let t0 = Wall::from_timestamp(1_800_000_000, 0).unwrap();
        let mut a = analyze::Analyzer::new(analyze::Opts::default());
        let (mut watch, mut at) = (IfindexWatch::default(), vec![]);
        for i in 0..60 {
            let ts = t0 + chrono::Duration::seconds(i);
            let env = |seq: u64, rec| Envelope { v: 1, run: "r1".into(), seq, ts, mono_ns: 0, rec };
            if let Some(ev) = resets(&mut watch, i) {
                at.push(i);
                a.push(&env(0, Record::Event(ev)));
            }
            let wifi = if bad.contains(&i) { PathState::LanDown } else { PathState::Ok };
            a.push(&env(1, Record::Sample(sample("wlo1", IfaceRole::Wifi, wifi))));
            a.push(&env(2, Record::Sample(sample("eth0", IfaceRole::Ethernet, PathState::Ok))));
        }
        (a.report(&[]).episodes.iter().map(|e| e.finding.attribution).collect(), at)
    }

    /// Task 0286, synthetic reproduction: the Wi-Fi driver resets at 11 s (ifindex 3 -> 7). The
    /// host poll runs at 0 s and 30 s. The tick sees the new index at 11 s: the reset explains the
    /// outage. Found by the host poll (the rule before), the alert came at 30 s, 18 s after the
    /// outage began, and the network was blamed.
    #[test]
    fn a_driver_reset_has_the_time_of_the_tick_that_saw_it() {
        let ifindex = |i: i64| if i < 11 { 3 } else { 7 };
        let tick = finding(12..18, |w, i| w.observe("wlo1", IfaceIndex::Known(ifindex(i))));
        assert_eq!(tick, (vec![Attribution::ObserverConfirmed], vec![11]), "found by the tick");
        let host_poll = finding(12..18, |w, i| if i % 30 == 0 { w.observe("wlo1", IfaceIndex::Known(ifindex(i))) } else { None });
        assert_eq!(host_poll, (vec![Attribution::Network], vec![30]), "control: found by the 30 s host poll");
    }

    /// Review 0286 M3: the interface is gone from 11 s to 17 s (no sysfs file) and comes back with
    /// ifindex 7 at 18 s; Wi-Fi fails from 11 s to 25 s. The reset has the time it began (11 s).
    /// Taken when the interface came back (the rule before), it was 7 s late and the network was
    /// blamed.
    #[test]
    fn a_driver_reset_with_a_gap_has_the_time_the_interface_went_away() {
        let ifindex = |i: i64| match i {
            ..11 => IfaceIndex::Known(3),
            11..18 => IfaceIndex::Gone,
            _ => IfaceIndex::Known(7),
        };
        let gap = finding(11..26, |w, i| w.observe("wlo1", ifindex(i)));
        assert_eq!(gap, (vec![Attribution::ObserverConfirmed], vec![11]), "the first tick without the interface");
        let on_return = finding(11..26, |w, i| ifindex(i).known().and_then(|x| w.observe("wlo1", IfaceIndex::Known(x))));
        assert_eq!(on_return, (vec![Attribution::Network], vec![18]), "control: the gap ignored");
    }

    /// Task 0334: a real AP outage from 40 s; the user pulls the USB Wi-Fi dongle at 43 s. The
    /// "interface gone" alert has the exact time: 3 s after the outage began, it is a consequence.
    /// Control: the dongle gone at 40 s (the outage start) still explains the outage.
    #[test]
    fn a_dongle_pulled_during_a_real_outage_does_not_take_the_blame() {
        let gone_at =
            |at: i64| move |w: &mut IfindexWatch, i: i64| w.observe("wlo1", if i < at { IfaceIndex::Known(3) } else { IfaceIndex::Gone });
        assert_eq!(finding(40..55, gone_at(43)), (vec![Attribution::Network], vec![43]), "pulled 3 s into the outage");
        assert_eq!(finding(40..55, gone_at(40)), (vec![Attribution::ObserverConfirmed], vec![40]), "gone at the start");
    }

    /// Task 0628, rule 6 of platform-signals 5.1: a link that nobody read is no change. The next link
    /// that is read is compared with the last one that was read.
    #[tokio::test]
    async fn an_unread_link_is_no_link_change() {
        let good = LinkState { present: true, up: true, carrier: true, prefix_len: Some(24), ..LinkState::default() };
        let down = LinkState { carrier: false, ..good.clone() };
        let (g, d) = (Some(&good), Some(&down));
        // (case, the link of each tick, (tick, carrier before, carrier after) of each `link_change`)
        let rows = [
            ("good, unread", vec![g, None, None], vec![]),
            ("good, unread, good", vec![g, None, g], vec![]),
            ("good, unread, down: one event, at the down tick", vec![g, None, None, d, d], vec![(3, true, false)]),
            ("unread first", vec![None, d, g], vec![(2, false, true)]),
        ];
        for (case, links, want) in rows {
            let dir = tempfile::tempdir().unwrap();
            let (ctx, _stop) = crate::fs_network_facts::ctx_on(dir.path(), &["lw7"], Default::default()).await;
            let mut feed = ctx.live.feed.subscribe();
            let mut got = Vec::new();
            let mut track = LinkTrack::default();
            for (tick, l) in links.into_iter().enumerate() {
                let l = l.cloned();
                let read = l.clone();
                track.link_of = Box::new(move |_, _| read.clone());
                assert_eq!(track.read(&ctx, "lw7").0, l, "{case}: tick {tick} gets what was read");
                for ev in crate::fs_network_facts::events_so_far(&ctx, &mut feed).await {
                    if let EventKind::LinkChange { from, to, .. } = ev {
                        got.push((tick, from.carrier, to.carrier));
                    }
                }
            }
            assert_eq!(got, want, "{case}");
        }
    }

    /// The tick reads the index through its reader and feeds the watch: a new index of the reader
    /// gives one alert.
    #[test]
    fn the_tick_feeds_the_index_it_reads_to_the_watch() {
        use std::sync::atomic::{AtomicU32, Ordering};
        let idx = std::sync::Arc::new(AtomicU32::new(3));
        let read = idx.clone();
        let mut track = LinkTrack::with_reader(Box::new(move |_| IfaceIndex::Known(read.load(Ordering::Relaxed))));
        assert!(track.driver_reset("wlo1").is_none(), "the first index");
        idx.store(7, Ordering::Relaxed);
        let Some(EventKind::HostAlert { alert, .. }) = track.driver_reset("wlo1") else { panic!("a new index is a reset") };
        assert_eq!(alert, HostAlertKind::DriverReset);
        assert!(track.driver_reset("wlo1").is_none(), "one alert");
    }
}
