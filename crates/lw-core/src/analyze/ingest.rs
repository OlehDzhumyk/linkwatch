//! Stage `ingest`: envelopes become the state that the other stages read ([`Ingested`]):
//! per-path accumulators (`accs::IfAcc`), closed episodes, the events that a stage reads, host
//! data and router and LAN samples. Streaming: [`Ingested::push`] takes one envelope at a time
//! and keeps no `Sample`.

use super::Opts;
use super::accs::PrevWifiCounters;
use super::engine::{HostAcc, IfAcc, is_evening, local_hour, minute};
use super::stages::episodes::{BadTick, ClosedEp};
use super::wifi_band;
use crate::classify::{OwnActivity, ScanTail, is_bad, is_no_link_tick, lacks_link};
use crate::model::*;
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeMap;

/// A longer time between two samples of a run is not the time of their deltas but a forward clock
/// step or a suspend: a late tick takes seconds, not more.
const MAX_SAMPLE_INTERVAL_S: f64 = 10.0;

/// The output of stage `ingest`.
#[derive(Default)]
pub(super) struct Ingested {
    pub(super) ifs: BTreeMap<String, IfAcc>,
    /// Closed episodes of all interfaces, in the order they closed (stage `episodes` adds the
    /// open ones and sorts).
    pub(super) closed: Vec<ClosedEp>,
    /// The events that a stage reads ([`keeps_event`]). Time-sorted after [`Ingested::seal`].
    pub(super) events: Vec<(DateTime<Utc>, EventKind)>,
    pub(super) speedtests: Vec<(DateTime<Utc>, String)>,
    pub(super) from: Option<DateTime<Utc>>,
    pub(super) to: Option<DateTime<Utc>>,
    /// Run and tick time of the last sample of each path ([`Ingested::since_last_sample`]).
    last_tick: BTreeMap<String, (String, DateTime<Utc>)>,
    /// When the ISP hop was known, run by run (any interface).
    pub(super) hop: super::hop::HopKnown,
    pub(super) host: HostAcc,
    pub(super) router_samples: Vec<(DateTime<Utc>, RouterSample)>,
    pub(super) lan_samples: Vec<(DateTime<Utc>, LanSample)>,
}

/// Events the stages read: `facts` (what explains an episode), `context` (notes and notices),
/// `masking` (monitor gaps). Other kinds (state and verdict changes, notes, stops, disk pressure,
/// fingerprints) are not kept: they are the most frequent kinds of a long session and no stage
/// looks at them. A stage that reads a new kind must add it here.
fn keeps_event(ev: &EventKind) -> bool {
    matches!(
        ev,
        EventKind::Start { .. }
            | EventKind::Roam { .. }
            | EventKind::ChannelChange { .. }
            | EventKind::ClockJump { .. }
            | EventKind::SuspendGap { .. }
            | EventKind::DroppedRecords { .. }
            | EventKind::TaskRestart { .. }
            | EventKind::Reconnect { .. }
            | EventKind::WifiDisconnect { .. }
            | EventKind::HostAlert { .. }
            | EventKind::Security { .. }
            | EventKind::LinkChange { .. }
    )
}

impl Ingested {
    /// Takes one envelope.
    pub(super) fn push(&mut self, opts: &Opts, e: &Envelope) {
        self.from = Some(self.from.map_or(e.ts, |f| f.min(e.ts)));
        self.to = Some(self.to.map_or(e.ts, |t| t.max(e.ts)));
        self.hop.push(e);
        match &e.rec {
            Record::Sample(s) => self.sample(opts, &e.run, e.sample_time(), s),
            Record::Event(ev) => {
                match ev {
                    EventKind::Roam { iface, .. } => self.ifs.entry(iface.clone()).or_default().radio.roams += 1,
                    EventKind::Reconnect { iface, .. } => self.ifs.entry(iface.clone()).or_default().radio.reconnects += 1,
                    _ => {}
                }
                if keeps_event(ev) {
                    self.events.push((e.ts, ev.clone()));
                }
            }
            Record::Wifi(w) => self.wifi(e.ts, w),
            Record::ChannelLoad(c) => {
                let a = self.ifs.entry(c.iface.clone()).or_default();
                a.radio.busy.push((e.ts, c.busy_pct));
                a.radio.rx_busy.push((e.ts, c.rx_pct));
            }
            Record::Router(r) => self.router_samples.push((e.ts, r.clone())),
            Record::Lan(l) => self.lan_samples.push((e.ts, l.clone())),
            Record::Speed(r) => {
                self.speedtests.push((e.ts, r.iface.clone()));
                if let Some(m) = r.mbps {
                    self.ifs.entry(r.iface.clone()).or_default().speed.push((e.ts, m));
                }
            }
            Record::Host(h) => self.host_sample(e.ts, h),
            _ => {}
        }
    }

    /// One host sample: throttling, clock sync, CPU, temperature and Wi-Fi power save.
    fn host_sample(&mut self, ts: DateTime<Utc>, h: &HostSample) {
        self.host.samples += 1;
        if h.throttled {
            self.host.throttled_at.push(ts);
        }
        if h.clock_synced == Some(false) {
            self.host.clock_unsynced = true;
        }
        if let Some(c) = h.cpu_pct {
            self.host.max_cpu = Some(self.host.max_cpu.map_or(c, |m| m.max(c)));
        }
        if let Some(t) = h.temp_c {
            self.host.max_temp = Some(self.host.max_temp.map_or(t, |m| m.max(t)));
        }
        if !h.wifi_power_save.is_empty() {
            self.host.power_save_known += 1;
            self.host.power_save_on += u64::from(h.wifi_power_save.values().any(|&on| on));
        }
        for (iface, &on) in &h.wifi_power_save {
            if on {
                self.host.power_save_ifaces.insert(iface.clone());
            }
        }
    }

    /// One Wi-Fi station record: power save, frequency, signal, channel and the counter deltas.
    fn wifi(&mut self, ts: DateTime<Utc>, w: &WifiStation) {
        if let Some(ps) = w.power_save {
            self.host.power_save_known += 1;
            self.host.power_save_on += u64::from(ps);
        }
        if w.power_save == Some(true) {
            self.host.power_save_ifaces.insert(w.iface.clone());
        }
        let a = self.ifs.entry(w.iface.clone()).or_default();
        if let Some(f) = w.freq_mhz {
            a.radio.wifi_freqs.push((ts, f));
        }
        if let Some(sig) = w.signal_dbm {
            a.radio.signal.push((ts, sig));
            if let Some(f) = w.freq_mhz {
                a.radio.bands.entry(wifi_band(f).into()).or_default().signal.push(sig);
            }
        }
        if let (Some(ch), Some(f)) = (w.channel, w.freq_mhz) {
            a.radio.bands.entry(wifi_band(f).into()).or_default().channels.insert(ch);
        }
        if w.connected {
            if let Some(prev) = a.counters.prev {
                let dt = (ts - prev.ts).num_milliseconds() as f64 / 1000.0;
                if dt > 0.0 && dt <= 120.0 {
                    if let (Some(r), Some(pr)) = (w.tx_retries, prev.retries) {
                        a.counters.secs += dt;
                        a.counters.tx_retries_total += u64::from(if r >= pr { r - pr } else { r });
                    }
                    if let (Some(f), Some(pf)) = (w.tx_failed, prev.failed) {
                        a.counters.tx_failed_total += u64::from(if f >= pf { f - pf } else { f });
                    }
                    if let (Some(bl), Some(pbl)) = (w.beacon_loss, prev.beacon_loss) {
                        a.counters.beacon_loss_total += u64::from(if bl >= pbl { bl - pbl } else { bl });
                    }
                }
            }
            a.counters.prev = Some(PrevWifiCounters { ts, retries: w.tx_retries, failed: w.tx_failed, beacon_loss: w.beacon_loss });
        } else {
            a.counters.prev = None;
        }
    }

    /// Seconds between this tick of the path and the one before it: the time that the byte and
    /// packet deltas cover. `None` for the first tick of a run, after a clock step (back, or
    /// forward beyond [`MAX_SAMPLE_INTERVAL_S`]), and in a
    /// recording without tick times (its write times are late by up to the probe timeout).
    fn since_last_sample(&mut self, run: &str, s: &Sample) -> Option<f64> {
        let t = s.t?;
        let (prev_run, prev) = self.last_tick.insert(s.iface.clone(), (run.to_string(), t))?;
        let secs = (t - prev).num_milliseconds() as f64 / 1000.0;
        (prev_run == run && secs > 0.0 && secs <= MAX_SAMPLE_INTERVAL_S).then_some(secs)
    }

    /// One sample: the tick of one path.
    fn sample(&mut self, opts: &Opts, run: &str, ts: DateTime<Utc>, s: &Sample) {
        let gap = opts.merge_gap_s;
        let tick = Duration::milliseconds((opts.tick_s * 1000.0) as i64);
        let tick_s = opts.tick_s;
        let interval_s = self.since_last_sample(run, s).unwrap_or(tick_s);
        let a = self.ifs.entry(s.iface.clone()).or_default();
        a.link.role = Some(s.role);
        if s.link.carrier {
            a.link.had_link = true;
            a.link.last_carrier = Some(ts);
        }
        // Link in this run: carrier, or a tick with link and address (a recording without
        // carrier data still has those).
        if (s.link.carrier || !lacks_link(s.state)) && a.link.linked_run.as_deref() != Some(run) {
            a.link.linked_run = Some(run.to_string());
        }
        let own = own_activity(a, run, ts, s);
        let linked_in_run = a.link.linked_run.as_deref() == Some(run);
        if is_no_link_tick(s.role, s.state, linked_in_run) {
            a.link.no_link_ticks += 1;
            // The live loop knows the carrier of this run only.
            let last = a.link.last_carrier.filter(|_| linked_in_run);
            match a.link.no_link.last_mut() {
                // The end never goes back: after a clock step back, `ts + tick` is before it.
                Some(iv) if (ts - iv.1).num_seconds() <= gap => (iv.1, iv.2) = (iv.1.max(ts + tick), last),
                _ => a.link.no_link.push((ts, ts + tick, last)),
            }
            return;
        }
        a.link.ticks += 1;
        record_coverage(a, ts, tick, gap);
        a.own.overrun_ticks += u64::from(s.overrun);
        if let Some(f) = s.freq_mhz {
            a.radio.last_freq_mhz = Some(f);
        }
        let freq = s.freq_mhz.or(a.radio.last_freq_mhz);
        let band = (s.role == IfaceRole::Wifi).then(|| freq.map(|f| wifi_band(f).to_string())).flatten();
        let self_traffic = record_self_traffic(a, ts, s, interval_s, opts);
        record_stall(a, ts, s, own, self_traffic, opts);
        if s.speedtest_active {
            record_loaded_rtt(a, s);
        }
        // Poor quality is a finding only when the network caused it, not our own load.
        let own_load = own.any() || s.overrun || self_traffic;
        a.degraded.feed(ts, s.state == PathState::Degraded && !own_load, gap, tick);
        let h = local_hour(ts, opts.tz) as usize;
        a.rtt.hour_ticks[h] += 1;
        let bad = is_bad(s.state);
        if bad {
            a.link.bad_ticks += 1;
            a.rtt.hour_loss[h] += 1;
        }
        if let Some(bname) = band.as_deref() {
            record_band(a, bname, s, bad, freq);
        }
        if !s.speedtest_active {
            record_rtt(a, ts, h, s);
        }
        // Episode tracking: a long enough gap closes the open episode, a bad tick extends it.
        if a.open.is_stale(ts, gap)
            && let Some(ep) = a.open.close(&s.iface, a.link.role, tick, tick_s)
        {
            self.closed.push(ep);
        }
        if bad {
            a.open.add_bad_tick(
                ts,
                BadTick { state: s.state, isp_known: self.hop.at(run), hour: h, band, overrun: s.overrun, own, self_traffic },
            );
        }
    }

    /// Time-order the lists that the stages search by binary search. Stable sorts, so equal
    /// timestamps keep their arrival order.
    pub(super) fn seal(&mut self) {
        self.events.sort_by_key(|(t, _)| *t);
        self.host.throttled_at.sort();
        self.router_samples.sort_by_key(|(t, _)| *t);
        self.lan_samples.sort_by_key(|(t, _)| *t);
        for a in self.ifs.values_mut() {
            a.radio.signal.sort_by_key(|(t, _)| *t);
            a.radio.busy.sort_by_key(|(t, _)| *t);
        }
    }
}

/// Extends the coverage of the path by one tick with link at `ts`. A tick within `gap_s` of the
/// last span extends it; a longer pause starts a new span.
pub(super) fn record_coverage(a: &mut IfAcc, ts: DateTime<Utc>, tick: Duration, gap_s: i64) {
    match a.link.coverage.last_mut() {
        Some(span) if (ts - span.1).num_seconds() <= gap_s => span.1 = span.1.max(ts + tick),
        _ => a.link.coverage.push((ts, ts + tick)),
    }
}

/// The monitor's own activity in this tick of the path. Fed on every tick, as in the live
/// classifier, so both see the same scan tail; a new run starts a new tail, as there.
pub(super) fn own_activity(a: &mut IfAcc, run: &str, ts: DateTime<Utc>, s: &Sample) -> OwnActivity {
    if a.own.scan_tail_run != run {
        a.own.scan_tail = ScanTail::default();
        a.own.scan_tail_run = run.to_string();
    }
    a.own.scan_tail.feed(s, ts)
}

/// The host's own load (outside our speed test) on this interface: counts a heavy tick and
/// returns true when this tick or one within the merge gap before it was heavy. The previous
/// previous ticks count: a path that just failed carries no bytes, but the load caused it.
/// `interval_s` is the time that the deltas of `s` cover.
pub(super) fn record_self_traffic(a: &mut IfAcc, ts: DateTime<Utc>, s: &Sample, interval_s: f64, opts: &Opts) -> bool {
    let secs = interval_s.max(0.2);
    let heavy = !s.speedtest_active
        && (s.rx_delta.saturating_add(s.tx_delta) as f64 * 8.0 / secs >= opts.self_traffic_bps
            || s.pkt_delta.is_some_and(|p| p as f64 / secs >= opts.self_traffic_pps));
    if heavy {
        a.own.self_traffic_ticks += 1;
        a.own.evening_self_ticks += u64::from(is_evening(ts, opts.tz));
        a.own.last_self_traffic = Some(ts);
    }
    heavy || a.own.last_self_traffic.is_some_and(|l| (ts - l).num_seconds() <= opts.merge_gap_s)
}

/// Stalls: the path answers, but so late that users notice a freeze. Ticks within the merge gap
/// are one stall. A stall during the host's own traffic is counted apart; ticks of our own speed
/// test, scan or scan tail and bad ticks are never stalls.
pub(super) fn record_stall(a: &mut IfAcc, ts: DateTime<Utc>, s: &Sample, own: OwnActivity, self_traffic: bool, opts: &Opts) {
    let gw_slow = s.gw.as_ref().and_then(|g| g.rtt_ms).is_some_and(|r| r > opts.stall_gw_ms);
    let net_slow = s.net.rtt_ms.is_some_and(|r| r > opts.stall_net_ms);
    if own.any() || is_bad(s.state) || !(gw_slow || net_slow) {
        return;
    }
    if a.stall.last_stall.is_none_or(|l| (ts - l).num_seconds() > opts.merge_gap_s) {
        if self_traffic {
            a.stall.self_traffic_stalls += 1;
        } else {
            a.stall.stalls += 1;
            a.stall.stall_events.push((ts, s.rx_delta.saturating_add(s.tx_delta)));
        }
    }
    a.stall.last_stall = Some(ts);
}

/// RTTs of a tick during our own speed test (latency under load).
pub(super) fn record_loaded_rtt(a: &mut IfAcc, s: &Sample) {
    if let Some(r) = s.gw.as_ref().and_then(|g| g.rtt_ms) {
        a.rtt.loaded_gw.push(r as f32);
    }
    if let Some(r) = s.net.rtt_ms {
        a.rtt.loaded_net.push(r as f32);
    }
}

/// Counts one tick of a Wi-Fi band: ticks, bad ticks, idle RTTs and the channel.
pub(super) fn record_band(a: &mut IfAcc, band: &str, s: &Sample, bad: bool, freq: Option<u32>) {
    let ba = a.radio.bands.entry(band.to_string()).or_default();
    ba.ticks += 1;
    if bad {
        ba.bad_ticks += 1;
    }
    if !s.speedtest_active {
        if let Some(r) = s.gw.as_ref().and_then(|g| g.rtt_ms) {
            ba.gw.push(r as f32);
        }
        if let Some(r) = s.net.rtt_ms {
            ba.net.push(r as f32);
        }
    }
    if let Some(ch) = freq.and_then(crate::model::freq_to_channel) {
        ba.channels.insert(ch);
    }
}

/// Records the idle RTTs of one tick (the caller skips ticks of our own speed test).
/// Each value is kept once, in the per-hour list; the overall, evening and off-peak percentiles
/// pool those lists when the report is built (`stages::iface_report`). The minute buckets keep
/// raw values only for the newest minute (`minutes::MinuteRtts`).
pub(super) fn record_rtt(a: &mut IfAcc, ts: DateTime<Utc>, hour: usize, s: &Sample) {
    let gw = s.gw.as_ref().and_then(|g| g.rtt_ms);
    let net = s.net.rtt_ms;
    if let Some(r) = gw {
        a.rtt.hour_gw[hour].push(r as f32);
    }
    if let Some(r) = net {
        a.rtt.hour_net[hour].push(r as f32);
    }
    a.rtt.minutes.push(minute(ts), gw, net);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
    }

    fn sample(iface: &str, state: PathState) -> Sample {
        Sample {
            iface: iface.into(),
            role: if iface.starts_with('w') { IfaceRole::Wifi } else { IfaceRole::Ethernet },
            link: LinkState { carrier: true, ..LinkState::default() },
            gw: Some(if is_bad(state) { ProbeResult::fail("timeout") } else { ProbeResult::ok(2.0) }),
            isp: None,
            net: MultiResult { ok: if is_bad(state) { 0 } else { 3 }, of: 3, rtt_ms: Some(15.0) },
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state,
            speedtest_active: false,
            scan_active: false,
            overrun: false,
            t: None,
            freq_mhz: None,
            pkt_delta: None,
        }
    }

    fn env(run: &str, s: i64, rec: Record) -> Envelope {
        Envelope { v: 1, run: run.into(), seq: 0, ts: at(s), mono_ns: 0, rec }
    }

    /// Pushes one sample per second of `iface`: `state_at` gives the state of second `s`.
    fn feed(d: &mut Ingested, iface: &str, secs: std::ops::Range<i64>, state_at: impl Fn(i64) -> PathState) {
        for s in secs {
            d.push(&Opts::default(), &env("r1", s, Record::Sample(sample(iface, state_at(s)))));
        }
    }

    #[test]
    fn ticks_with_link_make_coverage_and_ticks_without_link_make_a_no_link_span() {
        let mut d = Ingested::default();
        feed(&mut d, "eth0", 0..100, |s| if (40..50).contains(&s) { PathState::LinkDown } else { PathState::Ok });
        let link = &d.ifs["eth0"].link;
        assert_eq!((link.ticks, link.no_link_ticks, link.bad_ticks), (90, 10, 0), "no-link ticks are not bad ticks");
        assert_eq!(link.coverage, [(at(0), at(40)), (at(50), at(100))], "the pause is longer than the merge gap");
        assert_eq!(link.no_link.len(), 1);
        assert_eq!((link.no_link[0].0, link.no_link[0].1), (at(40), at(50)));
        assert!(link.had_link);
        assert_eq!((d.from, d.to), (Some(at(0)), Some(at(99))));
    }

    #[test]
    fn a_bad_run_closes_as_one_episode_after_the_merge_gap() {
        let gap = Opts::default().merge_gap_s;
        let mut d = Ingested::default();
        feed(&mut d, "eth0", 0..20, |s| if (5..8).contains(&s) { PathState::LanDown } else { PathState::Ok });
        assert_eq!(d.closed.len(), 1, "the episode closed when the gap of {gap} s passed");
        let ep = &d.closed[0];
        assert_eq!((ep.start, ep.end, ep.ticks, ep.state), (at(5), at(8), 3, PathState::LanDown));
        assert_eq!(d.ifs["eth0"].link.bad_ticks, 3);
        // A bad tick at the end stays open: it is not in the closed list yet.
        feed(&mut d, "eth0", 20..21, |_| PathState::WanDown);
        assert_eq!(d.closed.len(), 1);
    }

    #[test]
    fn only_events_that_a_stage_reads_are_kept_and_roams_are_counted() {
        let mut d = Ingested::default();
        let roam = EventKind::Roam { iface: "wlo1".into(), from_bssid: None, to_bssid: None };
        d.push(&Opts::default(), &env("r1", 2, Record::Event(roam)));
        d.push(&Opts::default(), &env("r1", 1, Record::Event(EventKind::Note { text: "hello".into() })));
        d.push(&Opts::default(), &env("r1", 0, Record::Event(EventKind::ClockJump { wall_delta_s: 30.0, mono_delta_s: 0.0 })));
        d.seal();
        let kept: Vec<i64> = d.events.iter().map(|(t, _)| (*t - at(0)).num_seconds()).collect();
        assert_eq!(kept, [0, 2], "the note is not kept; the list is in time order");
        assert_eq!(d.ifs["wlo1"].radio.roams, 1);
    }

    #[test]
    fn the_scan_tail_of_a_path_starts_again_in_a_new_run() {
        let mut d = Ingested::default();
        let mut scan = sample("wlo1", PathState::Ok);
        scan.scan_active = true;
        d.push(&Opts::default(), &env("r1", 0, Record::Sample(scan)));
        let a = d.ifs.get_mut("wlo1").expect("path");
        assert!(own_activity(a, "r1", at(1), &sample("wlo1", PathState::Ok)).scan_tail, "one second after the scan");
        assert!(!own_activity(a, "r2", at(2), &sample("wlo1", PathState::Ok)).scan_tail, "a new run has no scan yet");
    }

    #[test]
    fn own_traffic_rate_uses_the_real_interval_between_two_samples() {
        // 2.6 MB is 10.4 Mbit/s over 2 s and 20.8 Mbit/s over the nominal 1 s tick; the limit is 10.
        let heavy = |gap_s: i64, bytes: u64, timed: bool| {
            let mut d = Ingested::default();
            for (s, rx) in [(0, 0), (gap_s, bytes)] {
                let mut x = sample("wlo1", PathState::Ok);
                x.rx_delta = rx;
                x.t = timed.then(|| at(s));
                d.push(&Opts::default(), &env("r1", s, Record::Sample(x)));
            }
            d.ifs["wlo1"].own.self_traffic_ticks
        };
        assert_eq!(heavy(2, 2_400_000, true), 0, "one skipped tick: 9.6 Mbit/s over 2 s");
        assert_eq!(heavy(2, 2_600_000, true), 1, "10.4 Mbit/s over 2 s is own load");
        assert_eq!(heavy(1, 1_300_000, true), 1, "10.4 Mbit/s in one tick");
        assert_eq!(heavy(3600, 2_600_000, true), 1, "a forward clock step: the nominal tick");
        // A recording without tick times has only write times, which are late by the probe time.
        assert_eq!(heavy(2, 1_300_000, false), 1, "no tick time: the nominal tick");
    }

    #[test]
    fn wifi_counters_add_deltas_and_take_a_reset_as_a_new_start() {
        let station = |s: i64, retries: u32| {
            let w = WifiStation { iface: "wlo1".into(), connected: true, tx_retries: Some(retries), ..WifiStation::default() };
            env("r1", s, Record::Wifi(w))
        };
        let mut d = Ingested::default();
        for (s, retries) in [(0, 100), (10, 130), (20, 5)] {
            d.push(&Opts::default(), &station(s, retries));
        }
        let c = &d.ifs["wlo1"].counters;
        assert_eq!(c.tx_retries_total, 35, "30 new retries, then the counter started again at 5");
        assert!((c.secs - 20.0).abs() < 1e-9);
    }
}
