//! The timing of one tick: suspend and clock-jump events, and the `overrun` flag.

use super::limits::{CLOCK_STEP_S, RTT_OVER_TIMEOUT_FRAC, RTT_OVER_TIMEOUT_MIN_MS};
use super::*;
use classify::limits::OVERRUN_PERIODS;

type Wall = chrono::DateTime<chrono::Utc>;

/// The clocks at the start of the last tick: wall clock, monotonic and boot clock.
pub(super) struct TickClock {
    period: Duration,
    /// The probe timeout (`probe_timeout_ms`).
    timeout: Duration,
    last: (Wall, u64, u64),
    /// The end of the probes of the last tick (monotonic ns), when they ran longer than the limit.
    /// That tick is overrun already, and the next tick starts late because of it.
    long_run_end: Option<u64>,
    /// The probes of the last tick ran longer than the limit (seen at the start of this tick).
    after_long_run: bool,
}

/// The time from the start of the last tick to this one, on each clock (seconds).
struct ClockStep {
    wall_d: f64,
    mono_d: f64,
    boot_d: f64,
    /// The tick started late: longer than the limit after the last tick start.
    late: bool,
}

impl TickClock {
    pub(super) fn new(period: Duration, timeout: Duration) -> Self {
        Self { period, timeout, last: (chrono::Utc::now(), mono_ns(), boot_ns()), long_run_end: None, after_long_run: false }
    }

    /// Emits the suspend and clock-jump events of this tick. Returns whether the tick started late.
    pub(super) fn start(&mut self, ctx: &Ctx, tick: u64, at: Wall, start_mono: u64) -> bool {
        let d = self.step(tick, at, start_mono, boot_ns());
        if tick > 0 {
            if d.boot_d - d.mono_d > CLOCK_STEP_S {
                ctx.emit(EventKind::SuspendGap { secs: d.boot_d - d.mono_d });
            } else if (d.wall_d - d.mono_d).abs() > CLOCK_STEP_S {
                ctx.emit(EventKind::ClockJump { wall_delta_s: d.wall_d, mono_delta_s: d.mono_d });
            }
        }
        d.late
    }

    /// The `overrun` flag of a tick: it started late (`started_late`, from [`TickClock::start`]),
    /// its probes ran from `start_mono` to `end_mono` (monotonic ns) longer than the limit, or a
    /// probe of the tick read its answer clearly later than the probe timeout (`slowest_rtt_ms`, the
    /// largest RTT of the tick; the margin is in `limits`). A host stall inside the probe phase so marks the stalled tick
    /// itself, also when the stall is shorter than the limit. A long probe run is kept, so the next
    /// tick is not late only because of it (review 8 S2).
    pub(super) fn overrun(&mut self, started_late: bool, start_mono: u64, end_mono: u64, slowest_rtt_ms: Option<f64>) -> bool {
        let long_run = self.longer_than_limit(end_mono.saturating_sub(start_mono) as f64 / 1e9);
        self.long_run_end = long_run.then_some(end_mono);
        started_late || long_run || slowest_rtt_ms.is_some_and(|r| r > self.rtt_limit_ms())
    }

    /// The lateness of this tick for the live hold: its `overrun` flag, and whether the last tick
    /// ran long.
    pub(super) fn late(&self, overrun: bool) -> Late {
        Late { overrun, after_long_run: self.after_long_run }
    }

    /// The RTT above which the tick is overrun: the probe timeout and a margin for timer jitter.
    fn rtt_limit_ms(&self) -> f64 {
        let timeout_ms = self.timeout.as_secs_f64() * 1000.0;
        timeout_ms + RTT_OVER_TIMEOUT_MIN_MS.max(timeout_ms * RTT_OVER_TIMEOUT_FRAC)
    }

    fn longer_than_limit(&self, secs: f64) -> bool {
        secs > self.period.as_secs_f64() * OVERRUN_PERIODS
    }

    /// A tick is late when it started longer than the limit after the last tick start. After a
    /// long probe run of the last tick (overrun already) the time counts from the end of that run:
    /// a host stall after it still makes this tick late.
    fn step(&mut self, tick: u64, at: Wall, start_mono: u64, boot: u64) -> ClockStep {
        let mono_d = start_mono.saturating_sub(self.last.1) as f64 / 1e9;
        let after_long_run = self.long_run_end.take().map(|end| start_mono.saturating_sub(end) as f64 / 1e9);
        self.after_long_run = after_long_run.is_some();
        let d = ClockStep {
            wall_d: (at - self.last.0).num_milliseconds() as f64 / 1000.0,
            mono_d,
            boot_d: boot.saturating_sub(self.last.2) as f64 / 1e9,
            late: tick > 0 && self.longer_than_limit(after_long_run.unwrap_or(mono_d)),
        };
        self.last = (at, start_mono, boot);
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000_000;

    /// One tick on fake clocks: start and end of the probes, in ms after the previous tick start.
    /// Returns the `overrun` flag of the tick.
    fn tick(c: &mut TickClock, n: u64, start_ms: u64, end_ms: u64) -> bool {
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let start = 10 * S + start_ms * 1_000_000;
        let d = c.step(n, t0 + chrono::Duration::milliseconds(start_ms as i64), start, start);
        c.overrun(d.late, start, 10 * S + end_ms * 1_000_000, None)
    }

    fn clock() -> TickClock {
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        TickClock {
            period: Duration::from_millis(1000),
            timeout: Duration::from_millis(900),
            last: (t0, 10 * S, 10 * S),
            long_run_end: None,
            after_long_run: false,
        }
    }

    /// Task 0285, synthetic case: period 1 s; the host is frozen from 0.3 s to 2.8 s of tick N.
    /// Review 8 S2: tick N+1 starts late only because tick N ran long, and its probes run on time:
    /// it is not overrun. A second stall after the long run still marks tick N+1.
    #[test]
    fn a_host_stall_marks_the_stalled_tick_and_not_the_next_tick_on_time() {
        let mut c = clock();
        let flags = [tick(&mut c, 1, 1000, 1050), tick(&mut c, 2, 2000, 4800), tick(&mut c, 3, 5000, 5050), tick(&mut c, 4, 6000, 6050)];
        assert_eq!(flags, [false, true, false, false], "tick N ran 2.8 s; tick N+1 started 0.2 s after its end");
        // Review round 3 f11: the live hold learns which tick follows a long run.
        let after = |c: &mut TickClock, n, start, end| {
            let flag = tick(c, n, start, end);
            c.late(flag).after_long_run
        };
        let mut c = clock();
        let got = [after(&mut c, 1, 1000, 1050), after(&mut c, 2, 2000, 4800), after(&mut c, 3, 5000, 5050), after(&mut c, 4, 6000, 6050)];
        assert_eq!(got, [false, false, true, false], "only the tick right after the 2.8 s run");
        let late_start = [after(&mut c, 5, 9000, 9050), after(&mut c, 6, 10000, 10050)];
        assert_eq!(late_start, [false, false], "control: a late start is no long run");
        let start = 10 * S + 11_000 * 1_000_000;
        let d = c.step(7, chrono::DateTime::from_timestamp(1_800_000_011, 0).unwrap(), start, start);
        assert!(c.overrun(d.late, start, start + 1_300_000_000, Some(1290.0)), "RTT-only overrun");
        assert!(!after(&mut c, 8, 12000, 12050), "control: the tick after an RTT-only overrun");
        let mut c = clock();
        let flags = [tick(&mut c, 1, 1000, 1050), tick(&mut c, 2, 2000, 4800), tick(&mut c, 3, 7000, 7050)];
        assert_eq!(flags, [false, true, true], "tick N+1 started 2.2 s after the end of tick N: a second stall");
        let mut c = clock();
        let flags = [tick(&mut c, 1, 1000, 1050), tick(&mut c, 2, 4000, 4050), tick(&mut c, 3, 5000, 5050)];
        assert_eq!(flags, [false, true, false], "control: a stall between two short ticks marks the late tick");
    }

    #[test]
    fn a_tick_at_the_limit_is_not_overrun() {
        let mut c = clock();
        assert!(!c.overrun(false, 5 * S, 5 * S + 1_500_000_000, None), "1.5 s is the limit");
        assert!(c.overrun(false, 5 * S, 5 * S + 1_501_000_000, None));
        assert!(c.overrun(true, 5 * S, 5 * S + 10, None), "a late start stays overrun");
    }

    /// Task 0301: period 1000 ms, timeout 900 ms; the host is frozen from 0.05 s to 1.30 s of the
    /// tick, and the gateway answer is read with RTT 1290 ms. The tick ran 1.3 s, below the limit.
    /// An RTT above the probe timeout cannot happen on a responsive host: the tick is overrun.
    #[test]
    fn an_rtt_above_the_probe_timeout_marks_the_tick() {
        let mut c = clock();
        let (start, end) = (5 * S, 5 * S + 1_300_000_000);
        assert!(c.overrun(false, start, end, Some(1290.0)), "the freeze is in the RTT");
        assert!(!c.overrun(false, start, end, Some(900.0)), "an RTT at the timeout is possible on a responsive host");
        assert!(!c.overrun(false, start, end, Some(900.4)), "review 0286 S1: timer jitter after the timeout");
        assert!(!c.overrun(false, start, end, Some(950.0)), "the margin: 50 ms (5 % of 900 ms is less)");
        assert!(c.overrun(false, start, end, Some(950.5)), "above the margin");
        assert!(!c.overrun(false, start, end, None), "no answer: no RTT to judge");
    }

    /// A good Wi-Fi tick with the gateway RTT `gw_ms` and the flag `overrun`.
    fn sample(gw_ms: f64, overrun: bool) -> Sample {
        Sample {
            v6: Default::default(),
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            link: Some(LinkState { present: true, up: true, carrier: true, ..LinkState::default() }),
            gw: Some(ProbeResult::ok(gw_ms)),
            isp: None,
            net: MultiResult { ok: 3, of: 3, rtt_ms: Some(15.0), host_ms: None },
            tcp: None,
            dns: None,
            rx_delta: Some(0),
            tx_delta: Some(0),
            state: PathState::Ok,
            speedtest_active: false,
            overrun,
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

    /// Review 0304 f1 and f7, the whole way, one Wi-Fi path: the host freezes in tick 6 (its probes
    /// run 2.8 s or 12 s; the answers came before the freeze), and tick 7 fails on time (driver
    /// recovery). Tick 7 is not overrun (S2), but its episode counts it as late: the report
    /// blames the host, not the network. Without the rule the episode had no late tick.
    #[test]
    fn a_failure_right_after_a_host_freeze_is_blamed_on_the_host() {
        for ran_ms in [2800u64, 12_000] {
            let mut c = clock();
            let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
            let mut a = analyze::Analyzer::new(analyze::Opts::default());
            let mut flags = vec![];
            let mut start_ms = 0;
            for tick_no in 1..=14u64 {
                // Ticks on the 1 s grid; after the freeze the next tick starts 0.2 s after its end.
                start_ms = if tick_no == 7 { start_ms + ran_ms + 200 } else { start_ms + 1000 };
                let run_ms = if tick_no == 6 { ran_ms } else { 50 };
                let overrun = tick(&mut c, tick_no, start_ms, start_ms + run_ms);
                flags.push(overrun);
                let mut s = sample(4.0, overrun);
                if tick_no == 7 {
                    (s.gw, s.net.ok, s.state) = (Some(ProbeResult::fail("timeout")), 0, PathState::LanDown);
                }
                let ts = t0 + chrono::Duration::milliseconds(start_ms as i64);
                s.t = Some(ts);
                a.push(&Envelope { v: 1, run: "r1".into(), seq: tick_no, ts, mono_ns: start_ms * 1_000_000, rec: Record::Sample(s) });
            }
            assert_eq!(&flags[5..7], [true, false], "{ran_ms} ms: the freeze tick is overrun, the tick on time after it is not");
            let r = a.report(&[]);
            let ep = r.episodes.iter().find(|e| e.iface == "wlo1").expect("one episode");
            assert_eq!(ep.ticks, 1, "{ran_ms} ms: {ep:#?}");
            assert_eq!(ep.origin, IncidentOrigin::Observer, "{ran_ms} ms: {:#?}", ep.finding);
        }
    }

    /// Task 0301, the whole way: the 1.3 s freeze of tick 5 gives no network stall in the report.
    /// The rule of task 0285 alone (`slowest_rtt_ms` not used) gives one.
    #[test]
    fn a_freeze_shorter_than_the_limit_is_no_network_stall() {
        let stalls = |use_rtt: bool| {
            let mut c = clock();
            let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
            let mut a = analyze::Analyzer::new(analyze::Opts::default());
            for sec in 0..10u64 {
                let (gw_ms, ran_ms) = if sec == 5 { (1290.0, 1300) } else { (4.0, 30) };
                let start = (100 + sec) * S;
                let overrun = c.overrun(false, start, start + ran_ms * 1_000_000, use_rtt.then_some(gw_ms));
                let ts = t0 + chrono::Duration::seconds(sec as i64);
                let rec = Record::Sample(sample(gw_ms, overrun));
                a.push(&Envelope { v: 1, run: "r1".into(), seq: sec, ts, mono_ns: start, rec });
            }
            a.report(&[]).ifaces.iter().find(|r| r.iface == "wlo1").map(|r| r.stalls)
        };
        assert_eq!(stalls(true), Some(0), "the stalled tick is overrun: no network stall");
        assert_eq!(stalls(false), Some(1), "control: the rule of task 0285 alone counts one network stall");
    }
}
