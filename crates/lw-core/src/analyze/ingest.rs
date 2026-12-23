//! Stage `ingest`: envelopes become the state that the other stages read ([`Ingested`]):
//! per-path accumulators (`accs::IfAcc`), closed episodes, the events that a stage reads, host
//! data, the router state and LAN samples. Streaming: [`Ingested::push`] takes one envelope at a time
//! and keeps no `Sample`.

use super::Opts;
use super::accs::PrevWifiCounters;
use super::engine::{HostAcc, IfAcc, local_hour};
use super::router_acc::RouterAcc;
use super::stages::dns_tally::DnsQuery;
use super::stages::episodes::{BadTick, ClosedEp};
use super::{DnsServerCount, wifi_band};
use crate::classify::{TickClass, WindowTick, carrier_of, discounted, has_link, is_bad, is_blind, share_tick, tick_class};
use crate::model::*;
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

mod record;
mod timing;
use record::*;
use timing::*;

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
    /// The load window of each speed test (stage `shared_wan`, task 0541).
    pub(super) speed_load: Vec<super::stages::shared_wan::SpeedLoad>,
    /// What tells the WAN of each path (stage `shared_wan`, task 0544).
    pub(super) wan_keys: super::stages::shared_wan::WanKeysByPath,
    pub(super) from: Option<DateTime<Utc>>,
    pub(super) to: Option<DateTime<Utc>>,
    /// When the ISP hop was known, run by run (any interface).
    pub(super) hop: super::hop::HopKnown,
    /// DNS queries and answers per server, over all paths ([`record_dns`]).
    pub(super) dns_servers: BTreeMap<Ipv4Addr, DnsServerCount>,
    pub(super) host: HostAcc,
    pub(super) router: RouterAcc,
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
                super::stages::shared_wan::add_event_key(&mut self.wan_keys, &e.run, ev, opts.router_mac_hidden);
                if keeps_event(ev) {
                    self.events.push((e.ts, ev.clone()));
                }
            }
            Record::Wifi(w) => self.wifi(e.ts, w),
            Record::ChannelLoad(c) => {
                let a = self.ifs.entry(c.iface.clone()).or_default();
                super::busy::record_load(&mut a.radio, e.ts, c);
                a.radio.rx_busy.extend(c.rx_pct.map(|rx| (e.ts, rx)));
            }
            Record::Router(r) => self.router.push(e.ts, r),
            Record::Lan(l) => self.lan_samples.push((e.ts, l.clone())),
            Record::Speed(r) => {
                self.speedtests.push((e.ts, r.iface.clone()));
                self.speed_load.extend(super::stages::shared_wan::SpeedLoad::of(e.ts, r, opts.tick_s));
                // A test that ended with an error measured a part of a transfer: no line speed
                // (task 0541). Its load still counts (`speedtests`, `speed_load`).
                if let Some(m) = r.mbps.filter(|_| r.err.is_none()) {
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
        for (iface, &on) in &h.wifi_power_save {
            self.power_save_reading(ts, iface, on, true);
        }
    }

    /// One power-save reading of `iface` at `ts`, from the host stream (`host`) or the Wi-Fi
    /// station stream (task 0496).
    fn power_save_reading(&mut self, ts: DateTime<Utc>, iface: &str, on: bool, host: bool) {
        let a = self.host.power_save.entry(iface.to_string()).or_default();
        if host {
            a.host.add(on)
        } else {
            a.station.add(on)
        }
        if on {
            a.on_at.push(ts);
            self.host.power_save_ifaces.insert(iface.to_string());
        }
    }

    /// One Wi-Fi station record: power save, frequency, signal, channel and the counter deltas.
    fn wifi(&mut self, ts: DateTime<Utc>, w: &WifiStation) {
        if let Some(on) = w.power_save {
            self.power_save_reading(ts, &w.iface, on, false);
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
        // A link that was not read names no gateway: the key keeps what other ticks gave.
        if let Some(g) = s.link.as_ref().and_then(|l| l.gateway) {
            super::stages::shared_wan::add_gateway(&mut self.wan_keys, &s.iface, g);
        }
        // `entry` would allocate the key on every sample; a new path is rare.
        if !self.ifs.contains_key(&s.iface) {
            self.ifs.insert(s.iface.clone(), IfAcc::default());
        }
        let Some(a) = self.ifs.get_mut(&s.iface) else { return };
        a.open.enter_run(run);
        let (interval_s, late, gap_s) = tick_timing(a, run, s, tick_s, mono_ns);
        let host_late = late.host_late();
        let linked_in_run = record_link(&mut a.link, run, ts, s);
        let (own, loss_window) = own_activity(a, run, ts, s, opts.window_ticks);
        record_dns(&mut self.dns_servers, s, discounted(own.any(), host_late));
        let class = tick_class(s.role, s.state, linked_in_run);
        let no_link = class == TickClass::NoLink;
        let bad = is_bad(s.state);
        // The analyzer's copy of the classifier's loss window, with the heavy ticks marked (tasks
        // 0358, 0372; ANALYSIS-MAP D5). Every tick enters it, also one without link. While it
        // holds a heavy tick with loss, a `degraded` state is no network evidence.
        let heavy = is_heavy(s, interval_s, opts);
        loss_window.push(s, WindowTick { state: s.state, own: own.any(), late: host_late, heavy });
        let in_window = loss_window.holds_own_loss();
        record_own_air(&mut a.radio, ts, s, interval_s, own);
        let prev_bad = step_prev_bad(a, bad && !no_link);
        a.link.not_measured.feed(class, ts, tick);
        a.link.witness.feed(ts, class, is_blind(s));
        if no_link {
            a.open.add_no_link_tick();
            record_no_link(&mut a.link, run, ts, tick, gap, linked_in_run);
            return;
        }
        record_coverage(a, ts, tick, gap, class);
        let measured = class == TickClass::Measured;
        if measured {
            a.link.gateway.feed(s);
        }
        a.own.overrun_ticks += u64::from(s.overrun);
        let band = band_of(a, s);
        let load = TickLoad { own: own.any(), host_late, heavy, in_window, measured };
        let (self_traffic, h) = record_quality(a, (ts, tick), s, load, band.as_ref().map(|(b, f)| (b.as_str(), *f)), opts);
        if measured && !(own.any() || host_late || self_traffic || in_window) {
            a.radio.channel.ticks.feed(ts, bad);
        }
        let late_s = late_time(&a.open, (late, prev_bad), (ts, gap), gap_s, tick_s);
        let bad_tick = bad.then(|| BadTick {
            state: s.state,
            isp_known: self.hop.at(run),
            hour: h,
            router_answered: crate::classify::router_answered(s),
            hop: crate::classify::HopTick::of(s, self.hop.at(run)),
            router: crate::classify::RouterAddr::of(s.link.as_ref()),
            band: band.map(|(b, _)| b),
            late_s,
            own,
            self_traffic,
            dns: DnsQuery::of(s),
            tcp_ok: s.tcp.as_ref().is_some_and(|t| t.ok > 0),
            debounce_ticks: opts.debounce_ticks,
        });
        let other = (!bad).then(|| NotBad { s, discounted: discounted(own.any(), late_s.is_some()), measured });
        let closed = track_episode(a, &s.iface, (ts, gap), (tick, tick_s), bad_tick, other);
        self.closed.extend(closed);
        if bad && let Some(note) = a.open.evidence_mut().tick_note() {
            share_tick(s.iface.as_str(), note, self.ifs.iter_mut().map(|(n, a)| (n.as_str(), a.open.evidence_mut())));
        }
    }

    /// Time-order the lists that the stages search by binary search. Stable sorts, so equal
    /// timestamps keep their arrival order.
    pub(super) fn seal(&mut self) {
        self.events.sort_by_key(|(t, _)| *t);
        self.host.throttled_at.sort();
        self.host.seal_power_save();
        self.lan_samples.sort_by_key(|(t, _)| *t);
        for a in self.ifs.values_mut() {
            a.radio.signal.sort_by_key(|(t, _)| *t);
        }
        super::busy::seal(&mut self.ifs);
    }
}

/// The load on one tick of a path: our own activity (`own`, [`crate::classify::OwnActivity::any`]),
/// a late host (`host_late`), the host's own heavy traffic (`heavy`, [`is_heavy`]), whether the
/// copy of the classifier's loss window holds a heavy tick with loss (`in_window`), and whether the
/// tick is [`TickClass::Measured`] (`measured`).
#[derive(Clone, Copy)]
struct TickLoad {
    own: bool,
    host_late: bool,
    heavy: bool,
    in_window: bool,
    measured: bool,
}

/// A tick with link that is not bad: good, or without a result (`measured` false).
struct NotBad<'a> {
    s: &'a Sample,
    /// The tick is no evidence (`classify::discounted`).
    discounted: bool,
    measured: bool,
}

/// The link part of one tick at `ts`: role, carrier, and the run in which the path had link.
/// Returns whether the path had link in this run (`classify::tick_class`).
fn record_link(l: &mut super::accs::LinkAcc, run: &str, ts: DateTime<Utc>, s: &Sample) -> bool {
    l.role = Some(s.role);
    // A tick that does not know the carrier (`None`) changes nothing here.
    let carrier = carrier_of(s);
    if carrier == Some(true) {
        l.had_link = true;
        l.last_carrier = Some(ts);
    }
    if has_link(carrier, s.state) && l.linked_run.as_deref() != Some(run) {
        l.linked_run = Some(run.to_string());
    }
    l.linked_run.as_deref() == Some(run)
}

/// The Wi-Fi band of the tick `s` and the frequency that gives it (the last known one when `s`
/// has none); `None` for a wired path or while no frequency is known.
fn band_of(a: &mut IfAcc, s: &Sample) -> Option<(String, u32)> {
    if let Some(f) = s.freq_mhz {
        a.radio.last_freq_mhz = Some(f);
    }
    let freq = s.freq_mhz.or(a.radio.last_freq_mhz);
    (s.role == IfaceRole::Wifi).then(|| freq.map(|f| (wifi_band(f).to_string(), f))).flatten()
}

/// The quality part of one tick with link at `ts`: own traffic, stalls, Degraded time, the hour
/// rows, the band and the RTT lists. Returns whether the tick is near own traffic and its local
/// hour. A tick without a result is no tick of the hour, band and own-traffic counts: there it would
/// be a good one (docs/design/not-measured-time.md §2).
fn record_quality(
    a: &mut IfAcc,
    (ts, tick): (DateTime<Utc>, Duration),
    s: &Sample,
    load: TickLoad,
    band: Option<(&str, u32)>,
    opts: &Opts,
) -> (bool, usize) {
    let host_late = load.host_late;
    let bad = is_bad(s.state);
    let self_traffic = record_self_traffic(a, ts, (load.heavy, load.measured), opts);
    let discounted = discounted(load.own, host_late);
    record_stall(a, ts, s, discounted, self_traffic, opts);
    // No RTT list takes a tick on which the host was late: its RTTs hold the freeze.
    if s.speedtest_active && !host_late {
        record_loaded_rtt(a, s);
    }
    // Poor quality is a finding only when the network caused it, not our own load.
    let own_load = discounted || self_traffic || load.in_window;
    a.degraded.feed(ts, s.state == PathState::Degraded && !own_load, opts.merge_gap_s, tick);
    let h = local_hour(ts, opts.tz) as usize;
    a.rtt.hour_ticks[h] += u64::from(load.measured);
    if bad {
        a.link.bad_ticks += 1;
        a.rtt.hour_loss[h] += 1;
    }
    if let Some((bname, freq)) = band {
        record_band(a, (bname, freq), s, bad, load);
    }
    if !s.speedtest_active && !host_late {
        record_rtt(a, ts, h, s);
    }
    (self_traffic, h)
}

/// Episode tracking of one tick with link at `ts` (`at`: with the merge gap): a long enough gap
/// closes the open episode, which it returns; a bad tick (`bad`) extends the open episode.
fn track_episode(
    a: &mut IfAcc,
    iface: &str,
    (ts, gap): (DateTime<Utc>, i64),
    (tick, tick_s): (Duration, f64),
    bad: Option<BadTick>,
    other: Option<NotBad<'_>>,
) -> Option<ClosedEp> {
    let closed = if a.open.is_stale(ts, gap) { a.open.close(iface, a.link.role, tick, tick_s) } else { None };
    if let Some(t) = bad {
        a.open.add_bad_tick(ts, t);
    } else if let Some(t) = other {
        a.open.add_not_bad_tick(t.s, t.discounted, t.measured);
    }
    closed
}

#[cfg(test)]
mod tests;
