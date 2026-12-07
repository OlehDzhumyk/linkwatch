//! Stage `ingest`: envelopes become the state that the other stages read ([`Ingested`]):
//! per-path accumulators (`accs::IfAcc`), closed episodes, the events that a stage reads, host
//! data and router and LAN samples. Streaming: [`Ingested::push`] takes one envelope at a time
//! and keeps no `Sample`.

use super::Opts;
use super::accs::{LastSend, LastTick, LinkAcc, PrevWifiCounters};
use super::attribution::OwnTicks;
use super::engine::{HostAcc, IfAcc, is_evening, local_hour, minute};
use super::limits::{MAX_SAMPLE_INTERVAL_S, MAX_SAMPLE_INTERVAL_TICKS};
use super::stages::episodes::{BadTick, ClosedEp};
use super::wifi_band;
use crate::classify::limits::OVERRUN_PERIODS;
use crate::classify::{OwnActivity, ScanTail, has_link, is_bad, is_no_link_tick};
use crate::model::*;
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeMap;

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
            Record::Sample(s) => self.sample(opts, &e.run, (e.sample_time(), e.mono_ns), s),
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

    /// One sample: the tick of one path, with its sample time and the monotonic time of its line.
    fn sample(&mut self, opts: &Opts, run: &str, (ts, mono_ns): (DateTime<Utc>, u64), s: &Sample) {
        let gap = opts.merge_gap_s;
        let tick = Duration::milliseconds((opts.tick_s * 1000.0) as i64);
        let tick_s = opts.tick_s;
        // `entry` would allocate the key on every sample; a new path is rare.
        if !self.ifs.contains_key(&s.iface) {
            self.ifs.insert(s.iface.clone(), IfAcc::default());
        }
        let Some(a) = self.ifs.get_mut(&s.iface) else { return };
        let (interval_s, after_long, gap_s) = tick_timing(a, run, s, tick_s, mono_ns);
        // The host was late in this tick, or it is the tick right after a long tick: before task
        // 0304 that tick was overrun too, and it can still fail or be slow from the stall.
        let host_late = s.overrun || after_long;
        let late_s = late_time(a, s, (ts, gap), (after_long, gap_s), tick_s);
        a.link.role = Some(s.role);
        if s.link.carrier {
            a.link.had_link = true;
            a.link.last_carrier = Some(ts);
        }
        if has_link(s.link.carrier, s.state) && a.link.linked_run.as_deref() != Some(run) {
            a.link.linked_run = Some(run.to_string());
        }
        let own = own_activity(a, run, ts, s);
        let linked_in_run = a.link.linked_run.as_deref() == Some(run);
        if is_no_link_tick(s.role, s.state, linked_in_run) {
            record_no_link(&mut a.link, run, ts, tick, gap, linked_in_run);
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
        record_stall(a, ts, s, own.any() || host_late, self_traffic, opts);
        // No RTT list takes a tick on which the host was late: its RTTs hold the freeze.
        if s.speedtest_active && !host_late {
            record_loaded_rtt(a, s);
        }
        // Poor quality is a finding only when the network caused it, not our own load.
        let own_load = own.any() || host_late || self_traffic;
        a.degraded.feed(ts, s.state == PathState::Degraded && !own_load, gap, tick);
        let h = local_hour(ts, opts.tz) as usize;
        a.rtt.hour_ticks[h] += 1;
        let bad = is_bad(s.state);
        a.own.prev_bad = bad;
        if bad {
            a.link.bad_ticks += 1;
            a.rtt.hour_loss[h] += 1;
        }
        if let Some(bname) = band.as_deref() {
            record_band(a, bname, s, bad, host_late, freq);
        }
        if !s.speedtest_active && !host_late {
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
                BadTick {
                    state: s.state,
                    isp_known: self.hop.at(run),
                    hour: h,
                    router_answered: crate::classify::router_answered(s),
                    band,
                    late_s,
                    sample_overrun: s.overrun,
                    own,
                    self_traffic,
                    debounce_ticks: opts.debounce_ticks,
                },
            );
        } else {
            a.open.add_good_tick();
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

/// The time that the deltas of `s` cover (the nominal tick when it is not known), whether the
/// tick before it on the path, in the same run, was a long tick: overrun, and this tick started
/// more than `OVERRUN_PERIODS` ticks after it, as after a long probe run (review 0304 f1, f6, f7).
/// A gap of any length counts: a long freeze also gives one. A recording without tick times
/// never has the rule; its writer flagged that tick itself. Rare cases where the live hold
/// (`TickClock`) differs (review round 3 f12): a clock step back over a long tick (no rule here;
/// a `ClockJump` event is in the log), and a clock step forward, a suspend or a tick task restart
/// after a tick late for another cause (the rule here; those events already name the host).
/// The third value is the wall time of a late tick (`attribution::OwnTicks::late_tick_s`, task
/// 0350): the monotonic gap since the line before it ([`since_last_send`]), not the gap of the
/// tick times, which a step of the wall clock moves (review 0350 f1).
fn tick_timing(a: &mut IfAcc, run: &str, s: &Sample, tick_s: f64, mono_ns: u64) -> (f64, bool, Option<f64>) {
    let send_gap = since_last_send(&mut a.last_send, run, mono_ns);
    let gap = since_last_sample(&mut a.last_tick, run, s.t);
    let prev_overrun = std::mem::replace(&mut a.own.prev_overrun, s.overrun);
    let after_long = prev_overrun && gap.is_some_and(|g| g > OVERRUN_PERIODS * tick_s);
    let max_s = MAX_SAMPLE_INTERVAL_S.max(MAX_SAMPLE_INTERVAL_TICKS * tick_s);
    (gap.filter(|g| *g <= max_s).unwrap_or(tick_s), after_long, send_gap)
}

/// The wall time of this tick when the host was late in it (`attribution::OwnTicks::late_tick_s`),
/// else `None`. `at`: the sample time and the merge gap; `timing`: after a long tick, and the
/// monotonic gap. The tick right after a long tick that was a bad tick of the open episode
/// takes its gap without the one-tick floor: the gap of the long tick and its own gap already
/// cover the wall span, and the floor would add up to one tick (review 0350 r2 f1). After a good
/// long tick, or when the episode closed between, the floor stays: one bad tick right after a
/// freeze is the host's (`run::tick::timing`). It reads and clears `prev_bad` (the caller sets it).
fn late_time(
    a: &mut IfAcc,
    s: &Sample,
    (ts, gap): (DateTime<Utc>, i64),
    (after_long, gap_s): (bool, Option<f64>),
    tick_s: f64,
) -> Option<f64> {
    let prev_bad = std::mem::replace(&mut a.own.prev_bad, false);
    if !(s.overrun || after_long) {
        return None;
    }
    let chained = after_long && !s.overrun && prev_bad && !a.open.is_stale(ts, gap);
    Some(OwnTicks::late_tick_s(gap_s, tick_s, !chained))
}

/// Seconds on `CLOCK_MONOTONIC` between the line of this sample of the path and the line before
/// it in the same run (`last`, which it updates). The writer stamps a line when the tick sends
/// it (`Envelope::mono_ns`), so a step of the wall clock does not move the gap, and a suspend
/// does not count (`Suspend` owns it). `None` for the first line of a run and for a line
/// without a monotonic time (`mono_ns` 0: lines made by a test or a tool, not by the writer).
fn since_last_send(last: &mut Option<LastSend>, run: &str, mono_ns: u64) -> Option<f64> {
    if mono_ns == 0 {
        *last = None;
        return None;
    }
    let prev = match last {
        Some(l) if l.run == run => std::mem::replace(&mut l.mono_ns, mono_ns),
        _ => {
            *last = Some(LastSend { run: run.to_string(), mono_ns });
            return None;
        }
    };
    let secs = mono_ns.checked_sub(prev)? as f64 / 1e9;
    (secs > 0.0).then_some(secs)
}

/// Seconds between the tick time of this sample of the path and the one before it (`last`, which
/// it updates). `None` for the first tick of a run, after a clock step back, and in a recording
/// without tick times (its write times are late by up to the probe timeout). The run name is
/// copied only when the run changes.
fn since_last_sample(last: &mut Option<LastTick>, run: &str, t: Option<DateTime<Utc>>) -> Option<f64> {
    let t = t?;
    let prev = match last {
        Some(l) if l.run == run => std::mem::replace(&mut l.t, t),
        _ => {
            *last = Some(LastTick { run: run.to_string(), t });
            return None;
        }
    };
    let secs = (t - prev).as_seconds_f64();
    (secs > 0.0).then_some(secs)
}

/// Counts a tick without link at `ts` and adds it to the spans without link of the path. A tick
/// within `gap_s` of the last span of the same run extends it. The live loop knows the carrier of
/// its own run only, so a new run starts a new span: else its carrier (`None` at first) would
/// replace the carrier of the old run, and the path would lose its part in the verdict of an
/// earlier episode (task 0324). The spans stay sorted and apart, as `windows::overlapping` needs.
fn record_no_link(a: &mut LinkAcc, run: &str, ts: DateTime<Utc>, tick: Duration, gap_s: i64, linked_in_run: bool) {
    a.no_link_ticks += 1;
    let last = a.last_carrier.filter(|_| linked_in_run);
    let same_run = a.no_link_run.as_deref() == Some(run);
    let start = match a.no_link.last_mut() {
        // The end never goes back: after a clock step back, `ts + tick` is before it.
        Some(iv) if same_run && (ts - iv.1).num_seconds() <= gap_s => {
            (iv.1, iv.2) = (iv.1.max(ts + tick), last);
            return;
        }
        // A new run after a clock step back: a span of its own would break the order. A tick in
        // the time of the last span gives it the carrier of the new run, as before task 0324: two
        // runs at the same time cannot both keep theirs. A tick before it changes nothing.
        Some(iv) if ts + tick <= iv.1 => {
            if ts + tick > iv.0 {
                iv.2 = last;
            }
            return;
        }
        // A new run within the gap starts where the last span ended: no time between them looks
        // linked (`coverage` bridges the gap), and a restart within one tick does not overlap.
        Some(iv) if (ts - iv.1).num_seconds() <= gap_s => iv.1,
        _ => ts,
    };
    a.no_link.push((start, ts + tick, last));
    a.no_link_run = Some(run.to_string());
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
/// ticks count: a path that just failed carries no bytes, but the load caused it.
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
/// are one stall. A stall during the host's own traffic is counted apart. Ticks of our own speed
/// test, scan or scan tail and ticks on which the host was late (`own_or_late`: overrun, so the
/// RTT includes its own freeze, or right after a long tick) and bad ticks are never stalls.
pub(super) fn record_stall(a: &mut IfAcc, ts: DateTime<Utc>, s: &Sample, own_or_late: bool, self_traffic: bool, opts: &Opts) {
    let gw_slow = s.gw.as_ref().and_then(|g| g.rtt_ms).is_some_and(|r| r > opts.stall_gw_ms);
    let net_slow = s.net.rtt_ms.is_some_and(|r| r > opts.stall_net_ms);
    if own_or_late || is_bad(s.state) || !(gw_slow || net_slow) {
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

/// Counts one tick of a Wi-Fi band: ticks, bad ticks, idle RTTs (not of a tick on which the host
/// was late, `host_late`) and the channel.
pub(super) fn record_band(a: &mut IfAcc, band: &str, s: &Sample, bad: bool, host_late: bool, freq: Option<u32>) {
    let ba = a.radio.bands.entry(band.to_string()).or_default();
    ba.ticks += 1;
    if bad {
        ba.bad_ticks += 1;
    }
    if !s.speedtest_active && !host_late {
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

/// Records the idle RTTs of one tick (the caller skips ticks of our own speed test and ticks on
/// which the host was late).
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
mod tests;
