//! Stage `iface_report`: totals per interface, per band and per hour, and anomalous minutes.
//!
//! Observer-origin episodes and their ticks are left out of availability and of the per-band and
//! per-hour rows: the host failed there, not the network.

use super::super::coverage::CoverageTicks;
use super::super::detect::robust_anomalies;
use super::super::engine::{IfAcc, is_evening, local_hour};
use super::super::limits::{self, BUSY_ANOMALY_FLOOR_PCT, tick_floor};
use super::super::rtt_counts::{RttCounts, quantile};
use super::super::*;
use super::episodes::Tracked;
// The evening peak (18-24 local) for the peak and off-peak RTT percentiles.
use super::windows::{EVENING_HOURS as PEAK_HOURS, Span};

/// A percentile needs at least this many samples; fewer are no distribution.
/// Engineering estimate: with fewer than ten values the 95th percentile is the maximum.
const PERCENTILE_MIN_SAMPLES: usize = 10;
/// A stall on a Wi-Fi link counts as airtime congestion only when the local traffic stays below
/// this rate (bytes/s, 1 Mbit/s): the link was idle, so the delay came from other devices.
const AIRTIME_LOCAL_MAX_BPS: f64 = 125_000.0;
/// ... and the channel was busy at least this much (%) ...
const AIRTIME_BUSY_PCT: f64 = 55.0;
/// ... within this many seconds of the stall.
const AIRTIME_BUSY_WINDOW_S: i64 = 30;

/// Options of the stage.
pub(in crate::analyze) struct IfaceParams {
    pub tick_s: f64,
    pub tick: Duration,
    /// Episodes up to this length are micro-drops.
    pub micro_max_s: f64,
    /// Robust z-score threshold for anomalous minutes.
    pub z: f64,
    /// The session's time zone ([`Opts::tz`]).
    pub tz: FixedOffset,
    /// The report span in seconds (`coverage::span_s`), for the coverage of each path.
    pub span_s: f64,
    /// The start and the end of the session, for the times without a measurement.
    pub session: Option<Span>,
    /// The interfaces whose power-save state was read (`IfaceReport::power_save_read`).
    pub power_save_read: BTreeSet<String>,
}

#[derive(Default)]
pub(in crate::analyze) struct IfaceSummary {
    pub ifaces: Vec<IfaceReport>,
    pub anomalies: Vec<Anomaly>,
}

/// Ticks that belong to observer-origin episodes of one interface.
#[derive(Default)]
struct ObserverShare {
    ticks: u64,
    band_ticks: BTreeMap<String, u64>,
    hour_ticks: [u64; 24],
}

/// One report per interface, in the order of `ifs`. Settles the RTT counts in place.
pub(in crate::analyze) fn build(ifs: &mut BTreeMap<String, IfAcc>, episodes: &[Tracked], p: &IfaceParams) -> IfaceSummary {
    let mut out = IfaceSummary::default();
    for (name, a) in ifs.iter_mut() {
        let share = observer_share(episodes, name);
        let eps: Vec<&Episode> =
            episodes.iter().map(|(e, _)| e).filter(|e| e.iface == *name && e.origin != IncidentOrigin::Observer).collect();
        let r = iface_report(name, a, &eps, &share, p);
        out.anomalies.extend(anomalies(name, a, p.z));
        out.ifaces.push(r);
    }
    out
}

fn observer_share(episodes: &[Tracked], name: &str) -> ObserverShare {
    let mut share = ObserverShare::default();
    for (e, f) in episodes.iter().filter(|(e, _)| e.iface == name && e.origin == IncidentOrigin::Observer) {
        share.ticks += u64::from(e.ticks);
        for (b, c) in &f.bands {
            *share.band_ticks.entry(b.clone()).or_default() += u64::from(*c);
        }
        for (slot, cnt) in share.hour_ticks.iter_mut().zip(f.hour_ticks.iter()) {
            *slot += u64::from(*cnt);
        }
    }
    share
}

fn iface_report(name: &str, a: &mut IfAcc, eps: &[&Episode], share: &ObserverShare, p: &IfaceParams) -> IfaceReport {
    let micro = p.micro_max_s;
    let eff_ticks = a.link.ticks.saturating_sub(share.ticks);
    let eff_bad = a.link.bad_ticks.saturating_sub(share.ticks);
    let mut r = IfaceReport {
        iface: name.to_string(),
        role: a.link.role,
        ticks: eff_ticks,
        no_link_ticks: a.link.no_link_ticks,
        had_link: a.link.had_link,
        power_save_read: p.power_save_read.contains(name),
        gateway: a.link.gateway,
        not_measured: p.session.map(|s| a.link.not_measured.spans(s, p.tick)).unwrap_or_default(),
        coverage: coverage(a, eff_ticks, p),
        ..Default::default()
    };
    r.reconnects = a.radio.reconnects;
    r.stalls = a.stall.stalls;
    r.degraded_ticks = a.degraded.ticks;
    r.degraded_longest_s = a.degraded.longest_s;
    r.loaded_gw_rtt_med = quantile([&mut a.rtt.loaded_gw], 0.5);
    r.loaded_net_rtt_med = quantile([&mut a.rtt.loaded_net], 0.5);
    // A path whose every measured tick was the measuring host's is fully available; a path
    // without a measured tick shows 0, and `availability::lowest_path` never takes it.
    r.availability_pct = availability::path_pct(eff_ticks, eff_bad).unwrap_or(if a.link.ticks > 0 { 100.0 } else { 0.0 });
    r.micro_drops = eps.iter().filter(|e| e.duration_s <= micro).count() as u32;
    r.episodes = eps.len() as u32 - r.micro_drops;
    // A fold from +0.0, not `sum()`: the f64 sum of no items is -0.0, and the JSON shows the sign.
    r.down_s = eps.iter().map(|e| e.duration_s).fold(0.0, |s, d| s + d);
    r.longest_s = eps.iter().map(|e| e.duration_s).fold(0.0, f64::max);
    r.gw_rtt_med = quantile(&mut a.rtt.hour_gw, 0.5);
    r.net_rtt_med = quantile(&mut a.rtt.hour_net, 0.5);
    r.signal_med = median(a.radio.signal.iter().map(|(_, s)| f64::from(*s)));
    r.busy_med = median(a.radio.busy.iter().map(|(_, b)| *b));
    r.rx_busy_med = median(a.radio.rx_busy.iter().map(|(_, b)| *b));
    let peak = a.rtt.hour_net[PEAK_HOURS].iter().map(RttCounts::len).sum::<usize>();
    if peak >= PERCENTILE_MIN_SAMPLES {
        r.peak_net_rtt_p95 = quantile(&mut a.rtt.hour_net[PEAK_HOURS], 0.95);
    }
    let offpeak = a.rtt.hour_net.iter().map(RttCounts::len).sum::<usize>() - peak;
    if offpeak >= PERCENTILE_MIN_SAMPLES {
        let hours = a.rtt.hour_net.iter_mut().enumerate().filter(|(h, _)| !PEAK_HOURS.contains(h));
        r.offpeak_net_rtt_p95 = quantile(hours.map(|(_, l)| l), 0.95);
    }
    if a.link.role == Some(IfaceRole::Wifi) {
        r.wifi_airtime_congestion_stalls = airtime_congestion_stalls(a, p.tick_s);
    }
    r.speed_tests = a.speed.len() as u32;
    r.speed_med_mbps = median(a.speed.iter().map(|(_, m)| *m));
    r.speed_peak_med_mbps = evening_speed_med(&a.speed, p.tz);
    r.roams = a.radio.roams;
    r.self_traffic_s = a.own.self_traffic_ticks as f64 * p.tick_s;
    r.self_traffic_stalls = a.stall.self_traffic_stalls;
    r.tx_failed_total = a.counters.tx_failed_total;
    r.beacon_loss_total = a.counters.beacon_loss_total;
    if a.counters.secs > 0.0 {
        r.retry_rate_per_min = Some(a.counters.tx_retries_total as f64 / (a.counters.secs / 60.0));
    }
    r.bands = band_rows(a, eps, share, micro);
    r.hours = hour_rows(a, eps, share, micro, p.tz);
    r
}

/// The coverage of one path (task 0470): `eff_ticks` are its measured ticks without the ticks of
/// observer episodes, which are a part of their own.
fn coverage(a: &IfAcc, eff_ticks: u64, p: &IfaceParams) -> Coverage {
    let l = &a.link;
    let t = CoverageTicks { measured: eff_ticks, no_link: l.no_link_ticks, no_result: l.no_result_ticks, observer: l.ticks - eff_ticks };
    Coverage::of(t, p.tick_s, p.span_s)
}

/// Stalls on an idle local link that happened while the channel was busy.
fn airtime_congestion_stalls(a: &IfAcc, tick_s: f64) -> u32 {
    a.stall
        .stall_events
        .iter()
        .filter(|(st_ts, local_bytes)| {
            let local_bps = *local_bytes as f64 / tick_floor(tick_s);
            local_bps < AIRTIME_LOCAL_MAX_BPS
                && a.radio
                    .busy
                    .iter()
                    .any(|(bt, busy)| (*bt - *st_ts).num_seconds().abs() <= AIRTIME_BUSY_WINDOW_S && *busy >= AIRTIME_BUSY_PCT)
        })
        .count() as u32
}

fn band_rows(a: &mut IfAcc, eps: &[&Episode], share: &ObserverShare, micro: f64) -> Vec<BandStats> {
    let mut rows = Vec::new();
    for (bname, ba) in a.radio.bands.iter_mut() {
        let obs_bt = share.band_ticks.get(bname).copied().unwrap_or(0);
        let bt = ba.ticks.saturating_sub(obs_bt);
        if bt == 0 {
            continue;
        }
        let bbad = ba.bad_ticks.saturating_sub(obs_bt);
        let beps: Vec<&&Episode> = eps.iter().filter(|e| e.band.as_deref() == Some(bname.as_str())).collect();
        let bmicro = beps.iter().filter(|e| e.duration_s <= micro).count() as u32;
        let bep = beps.len() as u32 - bmicro;
        let sig_med = median(ba.signal.iter().map(|s| f64::from(*s)));
        rows.push(BandStats {
            band: bname.clone(),
            ticks: bt,
            bad_ticks: bbad,
            availability_pct: 100.0 * (1.0 - bbad as f64 / bt as f64),
            episodes: bep,
            micro_drops: bmicro,
            gw_rtt_med: quantile([&mut ba.gw], 0.5),
            net_rtt_med: quantile([&mut ba.net], 0.5),
            signal_med: sig_med,
            channels: ba.channels.iter().copied().collect(),
        });
    }
    rows
}

fn hour_rows(a: &mut IfAcc, eps: &[&Episode], share: &ObserverShare, micro: f64, tz: FixedOffset) -> Vec<HourRow> {
    let mut rows = Vec::new();
    for (h, &obs_ht) in share.hour_ticks.iter().enumerate() {
        let ht = a.rtt.hour_ticks[h].saturating_sub(obs_ht);
        if ht == 0 {
            continue;
        }
        let hloss = a.rtt.hour_loss[h].saturating_sub(obs_ht);
        let hu = h as u32;
        rows.push(HourRow {
            hour: hu,
            ticks: ht,
            loss_pct: 100.0 * hloss as f64 / ht as f64,
            gw_rtt_med: quantile([&mut a.rtt.hour_gw[h]], 0.5),
            gw_rtt_p95: quantile([&mut a.rtt.hour_gw[h]], 0.95),
            net_rtt_med: quantile([&mut a.rtt.hour_net[h]], 0.5),
            net_rtt_p95: quantile([&mut a.rtt.hour_net[h]], 0.95),
            episodes: eps.iter().filter(|e| e.duration_s > micro && local_hour(e.start, tz) == hu).count() as u32,
            micro_drops: eps.iter().filter(|e| e.duration_s <= micro && local_hour(e.start, tz) == hu).count() as u32,
        });
    }
    rows
}

/// Anomalous minutes (robust z on per-minute medians).
fn anomalies(name: &str, a: &mut IfAcc, z: f64) -> Vec<Anomaly> {
    let (gw_min, net_min) = a.rtt.minutes.series();
    let sig: Vec<(DateTime<Utc>, f64)> = a.radio.signal.iter().map(|(t, s)| (*t, -(*s as f64))).collect();
    let busy: Vec<(DateTime<Utc>, f64)> = a.radio.busy.clone();
    let mut out = Vec::new();
    for (metric, series, sign, floor) in [
        ("router RTT ms", gw_min, 1.0, None),
        ("internet RTT ms", net_min, 1.0, None),
        ("signal dBm (weaker)", sig, -1.0, None),
        ("channel busy %", busy, 1.0, Some(BUSY_ANOMALY_FLOOR_PCT)),
    ] {
        out.extend(robust_anomalies(name, metric, &series, z, sign, floor));
    }
    out
}

/// The median of the evening speed tests, only with at least `EVENING_SPEED_MIN_TESTS` of them on
/// at least `EVENING_SPEED_MIN_DAYS` local days (task 0541); fewer are not measured.
fn evening_speed_med(speed: &[(DateTime<Utc>, f64)], tz: FixedOffset) -> Option<f64> {
    let evening: Vec<&(DateTime<Utc>, f64)> = speed.iter().filter(|(t, _)| is_evening(*t, tz)).collect();
    let days: std::collections::BTreeSet<_> = evening.iter().map(|(t, _)| t.with_timezone(&tz).date_naive()).collect();
    if evening.len() < limits::EVENING_SPEED_MIN_TESTS || days.len() < limits::EVENING_SPEED_MIN_DAYS {
        return None;
    }
    median(evening.iter().map(|(_, m)| *m))
}

#[cfg(test)]
mod tests {
    use super::super::super::accs::{BandAcc, LinkAcc, RadioAcc, StallAcc};
    use super::super::episodes::EpFlags;
    use super::super::fixtures::{episode, t0};
    use super::*;

    fn params() -> IfaceParams {
        IfaceParams {
            tick_s: 1.0,
            tick: Duration::seconds(1),
            micro_max_s: 2.5,
            z: 4.0,
            tz: utc(),
            span_s: 1000.0,
            session: None,
            power_save_read: BTreeSet::new(),
        }
    }

    fn at(s: i64) -> DateTime<Utc> {
        t0() + Duration::seconds(s)
    }

    fn net(mut e: Episode) -> Tracked {
        e.origin = IncidentOrigin::Network;
        (e, EpFlags::default())
    }

    fn obs(mut e: Episode) -> Tracked {
        e.origin = IncidentOrigin::Observer;
        (e, EpFlags::default())
    }

    fn one_iface(ticks: u64, bad: u64) -> BTreeMap<String, IfAcc> {
        BTreeMap::from([(
            "eth0".to_string(),
            IfAcc { link: LinkAcc { role: Some(IfaceRole::Ethernet), ticks, bad_ticks: bad, ..Default::default() }, ..Default::default() },
        )])
    }

    #[test]
    fn availability_counts_bad_ticks_of_network_episodes_only() {
        let mut ifs = one_iface(1000, 60);
        // 10 s of the bad ticks came from the host.
        let eps = [
            net(episode("eth0", IfaceRole::Ethernet, 100, 50, PathState::LanDown)),
            obs(episode("eth0", IfaceRole::Ethernet, 500, 10, PathState::LanDown)),
        ];
        let s = build(&mut ifs, &eps, &params());
        let r = &s.ifaces[0];
        assert_eq!(r.ticks, 990, "observer ticks leave the denominator");
        assert!((r.availability_pct - 100.0 * (1.0 - 50.0 / 990.0)).abs() < 1e-9);
        assert_eq!((r.episodes, r.micro_drops), (1, 0));
        assert!((r.down_s - 50.0).abs() < 1e-9 && (r.longest_s - 50.0).abs() < 1e-9);
    }

    #[test]
    fn fs_a01_short_episodes_are_micro_drops() {
        let mut ifs = one_iface(100, 3);
        let eps = [
            net(episode("eth0", IfaceRole::Ethernet, 10, 2, PathState::LanDown)),
            net(episode("eth0", IfaceRole::Ethernet, 50, 3, PathState::LanDown)),
        ];
        let r = &build(&mut ifs, &eps, &params()).ifaces[0];
        assert_eq!((r.episodes, r.micro_drops), (1, 1), "2 s is at most the micro limit, 3 s is over it");
    }

    #[test]
    fn an_interface_without_ticks_has_zero_availability_and_all_ticks_observer_means_full() {
        let mut ifs = one_iface(0, 0);
        let r = &build(&mut ifs, &[], &params()).ifaces[0];
        assert_eq!(r.availability_pct, 0.0);
        // 0509: the JSON must say 0.0, not -0.0 (the f64 sum of no items is -0.0).
        assert_eq!(r.down_s.to_bits(), 0.0f64.to_bits(), "no episode: down_s is +0.0");
        let mut ifs = one_iface(10, 10);
        let eps = [obs(episode("eth0", IfaceRole::Ethernet, 0, 10, PathState::LanDown))];
        let r = &build(&mut ifs, &eps, &params()).ifaces[0];
        assert_eq!((r.ticks, r.availability_pct), (0, 100.0));
        assert_eq!(r.down_s.to_bits(), 0.0f64.to_bits(), "observer episodes only: down_s is +0.0");
    }

    #[test]
    fn rtt_medians_and_percentile_floor() {
        let mut ifs = one_iface(20, 0);
        let a = ifs.get_mut("eth0").expect("iface");
        a.rtt.hour_gw[3] = RttCounts::of([1.0, 3.0]);
        a.rtt.hour_gw[20] = RttCounts::of([2.0]);
        a.rtt.hour_net[20] = RttCounts::of((0..9).map(f64::from));
        a.rtt.hour_net[3] = RttCounts::of((0..5).map(f64::from));
        a.rtt.hour_net[4] = RttCounts::of((5..10).map(f64::from));
        let r = &build(&mut ifs, &[], &params()).ifaces[0];
        assert_eq!(r.gw_rtt_med, Some(2.0));
        assert_eq!(r.peak_net_rtt_p95, None, "nine samples are no percentile");
        assert_eq!(r.offpeak_net_rtt_p95, Some(9.0));
    }

    #[test]
    fn band_rows_skip_bands_that_only_the_observer_saw_and_split_episodes_by_band() {
        let mut ifs = BTreeMap::new();
        let mut a =
            IfAcc { link: LinkAcc { role: Some(IfaceRole::Wifi), ticks: 100, bad_ticks: 10, ..Default::default() }, ..Default::default() };
        a.radio.bands.insert("5 GHz".into(), BandAcc::default());
        a.radio.bands.get_mut("5 GHz").expect("band").ticks = 90;
        a.radio.bands.get_mut("5 GHz").expect("band").bad_ticks = 10;
        a.radio.bands.insert("2.4 GHz".into(), BandAcc::default());
        a.radio.bands.get_mut("2.4 GHz").expect("band").ticks = 10;
        ifs.insert("wlo1".to_string(), a);
        let mut e5 = episode("wlo1", IfaceRole::Wifi, 10, 10, PathState::LanDown);
        e5.band = Some("5 GHz".into());
        let mut eo = episode("wlo1", IfaceRole::Wifi, 100, 10, PathState::LanDown);
        eo.band = Some("2.4 GHz".into());
        let mut observer = obs(eo);
        observer.1.bands.insert("2.4 GHz".into(), 10);
        let s = build(&mut ifs, &[net(e5), observer], &params());
        let bands = &s.ifaces[0].bands;
        assert_eq!(bands.len(), 1, "all 2.4 GHz ticks belong to the observer episode");
        assert_eq!((bands[0].band.as_str(), bands[0].ticks, bands[0].episodes), ("5 GHz", 90, 1));
    }

    /// A day of one value per minute: `base` with a small jitter, and `rises` as
    /// (start minute, length in minutes, value).
    fn day(base: f64, rises: &[(i64, i64, f64)]) -> Vec<(DateTime<Utc>, f64)> {
        (0..1440)
            .map(|m| {
                let rise = rises.iter().find(|(start, len, _)| (*start..start + len).contains(&m));
                (at(60 * m), rise.map_or(base + 0.1 * (m % 3) as f64, |(_, _, v)| *v))
            })
            .collect()
    }

    /// Name, usual value, rises, anomalies to find.
    type Row<'a> = (&'a str, f64, &'a [(i64, i64, f64)], usize);

    /// A rise of the channel busy share is an anomaly only when it can hurt the connection
    /// (task 0198). RTT and signal have no such floor.
    #[test]
    fn busy_anomalies_start_at_a_floor_and_the_other_metrics_have_none() {
        let small: Vec<(i64, i64, f64)> = (0..10).map(|i| (100 + 100 * i, 1, 7.0)).collect();
        let mut mixed = small.clone();
        mixed.push((1200, 3, 40.0));
        let rows: [Row; 8] = [
            ("ten 1-minute rises to 7 % on 0.8 %", 0.8, &small, 0),
            ("the same day with 3 minutes at 40 %", 0.8, &mixed, 1),
            ("just below the floor", 0.8, &[(600, 3, 19.9)], 0),
            ("at the floor", 0.8, &[(600, 3, 20.0)], 1),
            ("25 % on a quiet channel", 0.8, &[(600, 3, 25.0)], 1),
            ("40 % on a quiet channel", 0.8, &[(600, 3, 40.0)], 1),
            ("55 % on a quiet channel", 0.8, &[(600, 3, 55.0)], 1),
            ("40 % where 30 % is usual", 30.0, &[(600, 3, 40.0)], 1),
        ];
        for (name, base, rises, want) in rows {
            let mut ifs = one_iface(100, 0);
            ifs.get_mut("eth0").expect("iface").radio.busy = day(base, rises);
            let got = build(&mut ifs, &[], &params()).anomalies;
            assert_eq!(got.len(), want, "{name}: {got:?}");
        }

        let mut ifs = one_iface(100, 0);
        let a = ifs.get_mut("eth0").expect("iface");
        for (t, ms) in day(2.0, &[(600, 3, 12.0)]) {
            a.rtt.minutes.push(t, Some(ms), Some(ms));
        }
        // -10 dBm to -17 dBm: the detector sees -(dBm), so both values are under the busy floor.
        a.radio.signal = day(10.0, &[(900, 3, 17.0)]).into_iter().map(|(t, v)| (t, -v as _)).collect();
        let got: Vec<String> = build(&mut ifs, &[], &params()).anomalies.into_iter().map(|a| a.metric).collect();
        assert_eq!(got, ["router RTT ms", "internet RTT ms", "signal dBm (weaker)"], "values under 20 stay anomalies");
    }

    #[test]
    fn airtime_congestion_needs_an_idle_link_and_a_busy_channel() {
        let mut a = IfAcc {
            radio: RadioAcc { busy: vec![(at(100), 60.0)], ..Default::default() },
            stall: StallAcc { stall_events: vec![(at(110), 1_000), (at(110), 500_000), (at(300), 1_000)], ..Default::default() },
            ..Default::default()
        };
        assert_eq!(airtime_congestion_stalls(&a, 1.0), 1, "heavy local traffic and a far-away stall do not count");
        a.radio.busy = vec![(at(100), 54.0)];
        assert_eq!(airtime_congestion_stalls(&a, 1.0), 0);
    }
}
