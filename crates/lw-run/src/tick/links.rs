//! The link state, kernel index and traffic counters of every interface, read once per tick, and
//! the events of their changes.

use super::*;
use lw_sense::counters::Counters;

/// What the last tick read of every interface.
#[derive(Default)]
pub(super) struct LinkTrack {
    links: HashMap<String, LinkState>,
    counters: HashMap<String, Counters>,
    ifindex: link::IfindexWatch,
}

impl LinkTrack {
    /// Reads the link state and the traffic since the last tick of `iface`. Emits a `LinkChange`
    /// event when the link state changed, and a `DriverReset` alert when the kernel index changed:
    /// both carry the time of this tick.
    pub(super) fn read(&mut self, ctx: &Ctx, iface: &str) -> (LinkState, Traffic) {
        if let Some(reset) = self.ifindex.observe(iface, link::ifindex_sysfs(iface)) {
            ctx.emit(reset);
        }
        let l = link::read(iface);
        if let Some(prev) = self.links.get(iface)
            && link_key(prev) != link_key(&l)
        {
            ctx.emit(EventKind::LinkChange { iface: iface.to_string(), from: prev.clone(), to: l.clone() });
        }
        self.links.insert(iface.to_string(), l.clone());
        let counters = Counters::read(iface);
        let traffic = counters.since(self.counters.insert(iface.to_string(), counters));
        (l, traffic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use analyze::attribution::Attribution;
    use link::IfindexWatch;

    type Wall = chrono::DateTime<chrono::Utc>;

    fn sample(iface: &str, role: IfaceRole, state: PathState) -> Sample {
        let bad = classify::is_bad(state);
        Sample {
            iface: iface.into(),
            role,
            link: LinkState { present: true, up: true, carrier: true, ..LinkState::default() },
            gw: Some(if bad { ProbeResult::fail("timeout") } else { ProbeResult::ok(3.0) }),
            isp: None,
            net: MultiResult { ok: if bad { 0 } else { 3 }, of: 3, rtt_ms: Some(15.0) },
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state,
            speedtest_active: false,
            overrun: false,
            scan_active: false,
            t: None,
            freq_mhz: None,
            pkt_delta: None,
        }
    }

    /// The finding of the one episode, and the times of the driver resets: Wi-Fi `wlo1` fails from
    /// 12 s to 18 s, Ethernet `eth0` stays fine. `resets` gives the time of each reset alert.
    fn finding(resets: impl Fn(&mut IfindexWatch, i64) -> Option<EventKind>) -> (Vec<Attribution>, Vec<i64>) {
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
            let wifi = if (12..18).contains(&i) { PathState::LanDown } else { PathState::Ok };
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
        let tick = finding(|w, i| w.observe("wlo1", Some(ifindex(i))));
        assert_eq!(tick, (vec![Attribution::ObserverConfirmed], vec![11]), "found by the tick");
        let host_poll = finding(|w, i| if i % 30 == 0 { w.observe("wlo1", Some(ifindex(i))) } else { None });
        assert_eq!(host_poll, (vec![Attribution::Network], vec![30]), "control: found by the 30 s host poll");
    }
}
