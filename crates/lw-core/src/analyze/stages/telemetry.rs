//! Stage `telemetry`: what the router and the LAN scan reported.
//!
//! [`router_events`] gives the times that explain an episode (used by the `facts` stage), and
//! [`router_report`] the router part of the `Report`, both from what ingest kept of the router
//! polls (`router_acc::RouterAcc`). [`lan_report`] summarizes the LAN samples, sorted by time.

use super::super::engine::is_evening;
use super::super::router_acc::RouterAcc;
use super::super::rtt_counts::quantile;
use super::super::*;
use super::windows::Span;

/// A LAN peak or off-peak median needs at least this many samples.
/// Engineering estimate: fewer samples are one scan, not a pattern.
const LAN_MIN_SAMPLES_PER_PERIOD: usize = 3;

/// Points in time at which the router itself reported a problem.
#[derive(Debug, Default, PartialEq)]
pub(in crate::analyze) struct RouterEvents {
    /// Estimated boot times of router reboots (uptime went back).
    pub reboots: Vec<DateTime<Utc>>,
    /// Spans in which the router said at its polls that its WAN was not up.
    pub wan_down: Vec<Span>,
}

/// Reboots (uptime went back) and WAN-down spans of the router, sorted.
pub(in crate::analyze) fn router_events(router: &RouterAcc) -> RouterEvents {
    RouterEvents { reboots: router.reboots(), wan_down: router.wan_down.clone() }
}

/// The router part of the report; `None` without a poll. `&mut` only settles the counts.
pub(in crate::analyze) fn router_report(router: &mut RouterAcc) -> Option<RouterReport> {
    if router.samples == 0 {
        return None;
    }
    Some(RouterReport {
        samples: router.samples,
        model: router.model.get(),
        link_down_mbps: router.link_down_mbps.get(),
        uptime_resets: router.reboots().len() as u32,
        wan_down_samples: router.wan_down_samples,
        wan_rx_mbps_med: quantile([&mut router.wan_rx_mbps], 0.5),
        wan_rx_mbps_p95: quantile([&mut router.wan_rx_mbps], 0.95),
        wan_rx_pps_med: quantile([&mut router.wan_rx_pps], 0.5),
        wan_rx_pps_p95: quantile([&mut router.wan_rx_pps], 0.95),
        wan_tx_pps_med: quantile([&mut router.wan_tx_pps], 0.5),
        wan_tx_pps_p95: quantile([&mut router.wan_tx_pps], 0.95),
        bytes_saturated: router.bytes_saturated,
    })
}

pub(in crate::analyze) fn lan_report(samples: &[(DateTime<Utc>, LanSample)], tz: FixedOffset) -> Option<LanReport> {
    if samples.is_empty() {
        return None;
    }
    let mut arp_all: Vec<f64> = Vec::with_capacity(samples.len());
    let mut ping_all: Vec<f64> = Vec::with_capacity(samples.len());
    let mut peak_arp: Vec<f64> = Vec::new();
    let mut offpeak_arp: Vec<f64> = Vec::new();
    let mut arp_max: Option<u32> = None;
    let mut unique_max: Option<u32> = None;
    for (ts, ls) in samples {
        let arp = f64::from(ls.arp_alive);
        arp_all.push(arp);
        ping_all.push(f64::from(ls.ping_alive));
        arp_max = Some(arp_max.map_or(ls.arp_alive, |m| m.max(ls.arp_alive)));
        unique_max = Some(unique_max.map_or(ls.unique_seen, |m| m.max(ls.unique_seen)));
        if is_evening(*ts, tz) {
            peak_arp.push(arp);
        } else {
            offpeak_arp.push(arp);
        }
    }
    Some(LanReport {
        samples: samples.len() as u64,
        arp_alive_med: median(arp_all),
        arp_alive_max: arp_max,
        ping_alive_med: median(ping_all),
        unique_seen_max: unique_max,
        peak_arp_alive_med: (peak_arp.len() >= LAN_MIN_SAMPLES_PER_PERIOD).then(|| median(peak_arp)).flatten(),
        offpeak_arp_alive_med: (offpeak_arp.len() >= LAN_MIN_SAMPLES_PER_PERIOD).then(|| median(offpeak_arp)).flatten(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::t0;
    use super::*;

    fn at(s: i64) -> DateTime<Utc> {
        t0() + Duration::seconds(s)
    }

    fn rs(s: i64, uptime: Option<u64>, wan: Option<&str>) -> (DateTime<Utc>, RouterSample) {
        (at(s), RouterSample { uptime_s: uptime, wan_status: wan.map(Into::into), ..Default::default() })
    }

    fn acc(polls: &[(DateTime<Utc>, RouterSample)]) -> RouterAcc {
        let mut a = RouterAcc::default();
        polls.iter().for_each(|(t, r)| a.push(*t, r));
        a
    }

    #[test]
    fn uptime_going_back_is_a_reboot_at_its_estimated_boot_time() {
        let samples = [rs(0, Some(5000), None), rs(60, Some(5060), None), rs(120, Some(20), None), rs(180, Some(80), None)];
        let ev = router_events(&acc(&samples));
        assert_eq!(ev.reboots, vec![at(100)], "boot = sample time minus uptime");
        assert!(ev.wan_down.is_empty());
        assert_eq!(router_report(&mut acc(&samples)).expect("report").uptime_resets, 1);
    }

    #[test]
    fn a_small_step_back_of_the_uptime_is_not_a_reboot() {
        let samples = [rs(0, Some(1000), None), rs(10, Some(980), None)];
        assert!(router_events(&acc(&samples)).reboots.is_empty());
        assert_eq!(router_report(&mut acc(&samples)).expect("report").uptime_resets, 0);
    }

    #[test]
    fn wan_down_samples_make_a_span_and_are_counted() {
        let samples = [
            rs(0, None, Some("Connected")),
            rs(10, None, Some("Disconnected")),
            rs(20, None, Some("Connected")),
            rs(30, None, Some("Unconfigured")),
        ];
        assert_eq!(router_events(&acc(&samples)).wan_down, vec![(at(10), at(30))], "polls 20 s apart are one span");
        assert_eq!(router_report(&mut acc(&samples)).expect("report").wan_down_samples, 2);
    }

    #[test]
    fn router_report_takes_the_latest_model_and_medians() {
        let a = RouterSample { model: Some("A".into()), wan_rx_mbps: Some(10.0), link_down_mbps: Some(100.0), ..Default::default() };
        let b = RouterSample { wan_rx_mbps: Some(30.0), bytes_saturated: true, ..Default::default() };
        let rep = router_report(&mut acc(&[(at(0), a), (at(10), b)])).expect("report");
        assert_eq!(rep.samples, 2);
        assert_eq!(rep.model.as_deref(), Some("A"));
        assert_eq!(rep.link_down_mbps, Some(100.0));
        assert!(rep.bytes_saturated);
        assert_eq!(rep.wan_rx_mbps_med, Some(30.0), "median of two values picks the upper index (percentile rule)");
        assert!(router_report(&mut acc(&[])).is_none());
    }

    #[test]
    fn lan_report_summarizes_counts_and_needs_samples_for_a_period_median() {
        let ls = |arp, ping, uniq| LanSample { arp_alive: arp, ping_alive: ping, unique_seen: uniq, ..Default::default() };
        let samples = [(at(0), ls(4, 3, 10)), (at(60), ls(8, 5, 12))];
        let rep = lan_report(&samples, utc()).expect("report");
        assert_eq!(rep.samples, 2);
        assert_eq!(rep.arp_alive_med, Some(6.0));
        assert_eq!(rep.arp_alive_max, Some(8));
        assert_eq!(rep.ping_alive_med, Some(4.0));
        assert_eq!(rep.unique_seen_max, Some(12));
        assert_eq!((rep.peak_arp_alive_med, rep.offpeak_arp_alive_med), (None, None), "two samples are too few for a period median");
        assert!(lan_report(&[], utc()).is_none());
    }
}
