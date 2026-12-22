//! Task 0358 (review 0340 Gemini r1 f6, ANALYSIS-MAP D5): own traffic is no network evidence in
//! the loss window. The classifier keeps a heavy own-traffic tick in its 30-tick loss window, so
//! a 2-tick burst with partial loss keeps the path `degraded` for one window. The recorded states
//! come from the classifier (`Reclassifier`), as the live loop records them; the table loads each
//! session with and without `--reclassify`.

use super::hop::{at, sample, session};
use super::*;
use crate::analyze::reclassify::Reclassifier;
use crate::model::{PathState, Record};

/// Bytes in one tick of a burst: 40 Mbit/s at one tick per second, above the 10 Mbit/s limit.
const BURST_BYTES: u64 = 5_000_000;

/// How one tick of the probed path looks: partial loss (one of three internet targets lost),
/// heavy own traffic, a late tick (`overrun`), no link (cable out), a new run (`r2`, a restart
/// of the monitor; it applies to both paths), a run without an id (`no_id`: `"run":""`, also on
/// both paths), a router that does not answer ICMP (`gw_silent`) or
/// is not probed (`gw_none`), and no internet target answers (`wan_down`: a bad state).
#[derive(Clone, Copy, Default)]
pub(super) struct Tick {
    pub(super) partial_loss: bool,
    pub(super) heavy: bool,
    pub(super) overrun: bool,
    pub(super) no_link: bool,
    pub(super) run2: bool,
    pub(super) no_id: bool,
    pub(super) gw_silent: bool,
    pub(super) gw_none: bool,
    pub(super) wan_down: bool,
}

/// A 10-minute session: `wlo1` ticks are `tick(sec)`, `eth0` stays healthy.
pub(super) fn own_traffic_session(tick: impl Fn(i64) -> Tick) -> tempfile::TempDir {
    session_on("wlo1", tick)
}

/// Marks one sample as `t` says.
fn mark(s: &mut crate::model::Sample, t: Tick) {
    if t.partial_loss {
        s.net.ok = 2;
    }
    if t.heavy {
        s.rx_delta = Some(BURST_BYTES);
    }
    s.overrun = t.overrun;
    if t.gw_silent {
        s.gw = Some(crate::model::ProbeResult::fail("timeout"));
    }
    if t.gw_none {
        s.gw = None;
    }
    if t.wan_down {
        (s.net.ok, s.net.rtt_ms) = (0, None);
    }
    if t.no_link {
        let l = s.link.as_mut().expect("a read link");
        (l.carrier, l.up, l.ipv4, l.gateway) = (false, false, None, None);
        (s.gw, s.isp, s.net.ok, s.net.rtt_ms) = (None, None, 0, None);
    }
}

/// A 10-minute session: the ticks of `iface` are `tick(sec)`, the other path stays healthy. The
/// states are those of the classifier, as recorded live.
fn session_on(iface_marked: &str, tick: impl Fn(i64) -> Tick) -> tempfile::TempDir {
    let mut samples = Vec::new();
    let mut mono = 0u64;
    let mut cls = Reclassifier::for_session(None);
    for sec in 0..600 {
        let t = tick(sec);
        for iface in ["eth0", "wlo1"] {
            let mut env = sample(iface, sec, mono, true, true, PathState::Unknown);
            if t.run2 {
                env.run = "r2".into();
            }
            if t.no_id {
                env.run = String::new();
            }
            if let Record::Sample(s) = &mut env.rec
                && iface == iface_marked
            {
                mark(s, t);
            }
            cls.apply(&mut env);
            samples.push(env);
            mono += 1;
        }
    }
    session(&samples, &[])
}

/// Three 2-tick bursts, 40 s apart (the input of task 0358).
pub(super) fn burst_at(sec: i64) -> bool {
    [100, 101, 140, 141, 180, 181].contains(&sec)
}

fn degraded_finding(r: &SessionResult) -> bool {
    r.report.findings_msg.iter().any(|m| m.code == "f_degraded")
}

fn wifi(r: &SessionResult) -> &crate::analyze::IfaceReport {
    r.report.ifaces.iter().find(|i| i.iface == "wlo1").unwrap()
}

#[test]
fn own_traffic_bursts_give_no_degraded_finding_but_idle_loss_does() {
    // Name, the Wi-Fi tick, a Degraded finding, the least longest Degraded run (s).
    type Row = (&'static str, fn(i64) -> Tick, bool, f64);
    let rows: [Row; 8] = [
        (
            "three heavy bursts with partial loss",
            |s| Tick { partial_loss: burst_at(s), heavy: burst_at(s), ..Default::default() },
            false,
            0.0,
        ),
        ("control: the same loss on idle ticks", |s| Tick { partial_loss: burst_at(s), ..Default::default() }, true, 20.0),
        // A real run (every 5th tick lost from 100 s to 400 s) with a burst at its end: the
        // burst must not hide the run before it.
        (
            "real loss run, heavy burst at its end",
            |s| Tick {
                partial_loss: (100..400).contains(&s) && s % 5 == 0 || (398..400).contains(&s),
                heavy: (398..400).contains(&s),
                ..Default::default()
            },
            true,
            250.0,
        ),
        ("real loss run, no burst", |s| Tick { partial_loss: (100..400).contains(&s) && s % 5 == 0, ..Default::default() }, true, 250.0),
        // Task 0372 (review 0358 Opus r3 f1): the router answered on 0..9 only. The window holds no
        // router answer later, so the lost router probe of a heavy tick is no loss there. The
        // heavy ticks and the merge gap after them break the run every 25 s (least run 15 s).
        (
            "r3 f1: router answered on 0..9 only, lossless heavy tick every 25 s in idle loss",
            |s| Tick { partial_loss: idle_loss(s), heavy: s % 25 == 12, gw_silent: s >= 10, ..Default::default() },
            true,
            15.0,
        ),
        // r3 f3: the router answers, stops for the 2 heavy ticks of a burst, answers again: the
        // window counts the 2 lost router probes (a Degraded window), and they are our own load.
        ("r3 f3: router loss on heavy bursts", |s| Tick { heavy: burst_at(s), gw_silent: burst_at(s), ..Default::default() }, false, 0.0),
        ("control: the same router loss on idle ticks", |s| Tick { gw_silent: burst_at(s), ..Default::default() }, true, 20.0),
        // r3 f2: run r2 starts with a heavy tick that loses the router probe before the router
        // answered in that run; the router answers from 301 s, one real router loss at 310 s. The
        // window counts both lost probes once the answer is in it (Degraded 314..329 s).
        (
            "r3 f2: heavy router-loss tick first in a run, the router answers after it",
            |s| Tick { heavy: s == 300, gw_silent: s == 300 || s == 310, run2: s >= 300, ..Default::default() },
            false,
            0.0,
        ),
    ];
    for (name, tick, want, least_run) in rows {
        let d = own_traffic_session(tick);
        for reclassify in [false, true] {
            let r = load(d.path(), &LoadOpts { reclassify, ..Default::default() }).unwrap();
            let w = wifi(&r);
            let what = format!("{name} (reclassify {reclassify}): {:?}, {} ticks", r.report.findings_msg, w.degraded_ticks);
            assert_eq!(degraded_finding(&r), want, "{what}");
            if want {
                assert!(w.degraded_longest_s >= least_run, "{what}: longest run {}", w.degraded_longest_s);
            } else {
                assert_eq!(w.degraded_ticks, 0, "{what}");
            }
            // Degraded is never an outage and own traffic never makes an incident here.
            assert!(r.report.episodes.is_empty(), "{what}: {:?}", r.report.episodes);
        }
    }
    // The recorded states hold the defect the analyzer must not count: the classifier still
    // marks the idle ticks after a burst `degraded`.
    let d = own_traffic_session(|s| Tick { partial_loss: burst_at(s), heavy: burst_at(s), ..Default::default() });
    let text = std::fs::read_to_string(d.path().join("samples-20270115.jsonl")).unwrap();
    let after = format!("\"ts\":{}", serde_json::to_string(&at(110)).unwrap());
    let line = text.lines().find(|l| l.contains(&after) && l.contains("wlo1")).unwrap();
    assert!(line.contains("\"degraded\""), "{line}");
}

/// Task 0378 (review w8-analyze r1 f1): a run without an id (`"run":""`) has the loss window of a
/// named run, `classify.window_ticks` long. Each row is compared with the same session with
/// named runs only. Writers always set a run id, so the case is latent.
#[test]
fn a_run_without_an_id_has_the_loss_window_of_a_named_run() {
    // Name, the tick, the Degraded ticks are zero (else: some, so the window size shows).
    type Row = (&'static str, fn(i64) -> Tick, bool);
    let rows: [Row; 5] = [
        ("three heavy bursts, no run id", |s| Tick { no_id: true, ..bursts(s) }, true),
        ("no run id first, then a named run", |s| Tick { run2: s >= 300, no_id: s < 300, ..bursts(s) }, true),
        ("a named run first, then no run id", |s| Tick { run2: s >= 300, no_id: s >= 300, ..bursts(s) }, true),
        // A burst just before a real loss run: the window hides the ticks of the run that follow
        // the burst within one window, no more and no fewer.
        ("window size, no run id", |s| Tick { no_id: true, ..burst_then_loss(s) }, false),
        ("window size, no run id after a named run", |s| Tick { run2: s >= 90, no_id: s >= 90, ..burst_then_loss(s) }, false),
    ];
    for (name, tick, none) in rows {
        let d = own_traffic_session(tick);
        let named = own_traffic_session(|s| Tick { no_id: false, ..tick(s) });
        for reclassify in [false, true] {
            let opts = LoadOpts { reclassify, ..Default::default() };
            let ticks = |dir: &Path| wifi(&load(dir, &opts).unwrap()).degraded_ticks;
            let (got, want) = (ticks(d.path()), ticks(named.path()));
            let what = format!("{name} (reclassify {reclassify}): {got} Degraded ticks, named run {want}");
            assert_eq!(got, want, "{what}");
            assert_eq!(want == 0, none, "{what}");
        }
    }
}

/// Three heavy bursts with partial loss at 100..181 s and again 300 s later.
fn bursts(s: i64) -> Tick {
    let b = burst_at(s) || burst_at(s - 300);
    Tick { partial_loss: b, heavy: b, ..Default::default() }
}

/// A heavy lossy burst at 98 and 99 s, then a real loss run.
fn burst_then_loss(s: i64) -> Tick {
    let b = (98..100).contains(&s);
    Tick { partial_loss: b || idle_loss(s), heavy: b, ..Default::default() }
}

/// The Degraded ticks of the session without the heavy ticks (`dir`, path `iface`) that the older
/// own-traffic rule drops in the session with them: a heavy tick and the ticks within the merge
/// gap after it (`own_load` in the analyzer's ingest). A late tick counts in neither session.
fn near_heavy_degraded(dir: &Path, iface: &str, with: fn(i64) -> Tick, without: fn(i64) -> Tick) -> u64 {
    let text = std::fs::read_to_string(dir.join("samples-20270115.jsonl")).unwrap();
    let states: Vec<PathState> = text
        .lines()
        .filter_map(|l| match serde_json::from_str::<crate::model::Envelope>(l).unwrap().rec {
            Record::Sample(s) if s.iface == iface => Some(s.state),
            _ => None,
        })
        .collect();
    let gap = lw_model::classify_cfg::MERGE_GAP_S;
    let near = |t: i64| (t - gap..=t).any(|h| h >= 0 && with(h).heavy);
    (0..600).filter(|&t| near(t) && states[t as usize] == PathState::Degraded && !without(t).overrun).count() as u64
}

/// Every 5th tick from 100 s to 400 s loses one of three internet targets: a real loss run.
fn idle_loss(s: i64) -> bool {
    (100..400).contains(&s) && s % 5 == 0
}

/// Review r1 of task 0358 (Opus f1, f2; gemini-4-neon f1, f2, f3): a heavy tick that the
/// classifier's loss window does not hold, or no longer holds, hides no real loss. A lossless heavy
/// tick, a late heavy tick, ticks without link that push the heavy tick out of the window and a
/// new run (an empty window) leave every path state as it was without the heavy tick. Review r2
/// (Opus and gemini-4-neon f1, f3): a router that never answers ICMP, or is not probed, is no
/// loss of the heavy tick; a heavy tick in a bad state is not in the window's count. Only the
/// older rule may drop Degraded ticks: the heavy tick and the ticks within the merge gap after it
/// (`own_load`). So the session with the heavy ticks has exactly the Degraded ticks of the session
/// without them, less those (f2).
#[test]
fn a_heavy_tick_outside_the_classifier_window_hides_no_real_loss() {
    // Every row is checked; the failures are listed together.
    let mut fails = Vec::new();
    for (name, iface, with, without) in hidden_loss_rows() {
        let (dw, dn) = (session_on(iface, with), session_on(iface, without));
        for reclassify in [false, true] {
            let opts = LoadOpts { reclassify, ..Default::default() };
            let (rw, rn) = (load(dw.path(), &opts).unwrap(), load(dn.path(), &opts).unwrap());
            let ticks = |r: &SessionResult| r.report.ifaces.iter().find(|i| i.iface == iface).map_or(0, |i| i.degraded_ticks);
            let (nw, nn) = (ticks(&rw), ticks(&rn));
            let want = nn - near_heavy_degraded(dn.path(), iface, with, without);
            let what = format!("{name} (reclassify {reclassify}): {nw} Degraded ticks with the heavy ticks, {nn} without, want {want}");
            let finding = (degraded_finding(&rw), degraded_finding(&rn));
            if nn == 0 || nw != want || finding.0 != finding.1 {
                fails.push(format!("{what}; finding with, without: {finding:?}"));
            }
        }
    }
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

/// Name, the marked path, the tick with the heavy traffic, the tick without it.
type HiddenLossRow = (&'static str, &'static str, fn(i64) -> Tick, fn(i64) -> Tick);

/// The rows of [`a_heavy_tick_outside_the_classifier_window_hides_no_real_loss`].
fn hidden_loss_rows() -> [HiddenLossRow; 9] {
    [
        (
            "Opus f1: lossless heavy tick every 25 s in idle loss",
            "wlo1",
            |s| Tick { partial_loss: idle_loss(s), heavy: s % 25 == 12, ..Default::default() },
            |s| Tick { partial_loss: idle_loss(s), ..Default::default() },
        ),
        (
            "neon f1: late heavy tick every 30 s in steady loss",
            "wlo1",
            |s| Tick { partial_loss: true, heavy: s % 30 == 7, overrun: s % 30 == 7, ..Default::default() },
            |s| Tick { partial_loss: true, overrun: s % 30 == 7, ..Default::default() },
        ),
        // One lossy heavy tick at 99 s (one lost tick is no Degraded), cable out for 30 ticks:
        // they push it out of the window before the loss run starts.
        (
            "neon f2: cable out after a heavy tick on eth0",
            "eth0",
            |s| Tick {
                partial_loss: s == 99 || (130..430).contains(&s) && s % 5 == 0,
                heavy: s == 99,
                no_link: (100..130).contains(&s),
                ..Default::default()
            },
            |s| Tick {
                partial_loss: s == 99 || (130..430).contains(&s) && s % 5 == 0,
                no_link: (100..130).contains(&s),
                ..Default::default()
            },
        ),
        // The last tick of run r1 is heavy and lossy; run r2 starts with an empty window.
        (
            "neon f3: a new run after a heavy tick",
            "wlo1",
            |s| Tick {
                partial_loss: s == 299 || (300..600).contains(&s) && s % 5 == 0,
                heavy: s == 299,
                run2: s >= 300,
                ..Default::default()
            },
            |s| Tick { partial_loss: s == 299 || (300..600).contains(&s) && s % 5 == 0, run2: s >= 300, ..Default::default() },
        ),
        (
            "r2 f1: router silent all session, lossless heavy tick every 25 s in idle loss",
            "wlo1",
            |s| Tick { partial_loss: idle_loss(s), heavy: s % 25 == 12, gw_silent: true, ..Default::default() },
            |s| Tick { partial_loss: idle_loss(s), gw_silent: true, ..Default::default() },
        ),
        (
            "r2 f1: router not probed, lossless heavy tick every 25 s in idle loss",
            "wlo1",
            |s| Tick { partial_loss: idle_loss(s), heavy: s % 25 == 12, gw_none: true, ..Default::default() },
            |s| Tick { partial_loss: idle_loss(s), gw_none: true, ..Default::default() },
        ),
        // The heavy tick loses every internet target: a bad state, so the window does not count it.
        (
            "r2 f3: heavy tick in a bad state every 25 s in idle loss",
            "wlo1",
            |s| Tick { partial_loss: idle_loss(s), heavy: s % 25 == 12, wan_down: s % 25 == 12, ..Default::default() },
            |s| Tick { partial_loss: idle_loss(s), wan_down: s % 25 == 12, ..Default::default() },
        ),
        // Task 0372 (review 0358 Opus r3 f1): the router answered in this run, but no window from
        // 40 s on holds an answer, so the heavy ticks (from 62 s) lose no probe the window counts.
        (
            "r3 f1: router answered on 0..9, then silent; lossless heavy tick every 25 s from 50 s",
            "wlo1",
            |s| Tick { partial_loss: idle_loss(s), heavy: s % 25 == 12 && s >= 50, gw_silent: s >= 10, ..Default::default() },
            |s| Tick { partial_loss: idle_loss(s), gw_silent: s >= 10, ..Default::default() },
        ),
        // The router answers, stops and answers again inside one window (0..9, 20..24), then never.
        (
            "0372: router answers, stops, answers again in one window; lossless heavy ticks after it",
            "wlo1",
            |s| Tick {
                partial_loss: idle_loss(s),
                heavy: s % 25 == 12 && s >= 50,
                gw_silent: !(s < 10 || (20..25).contains(&s)),
                ..Default::default()
            },
            |s| Tick { partial_loss: idle_loss(s), gw_silent: !(s < 10 || (20..25).contains(&s)), ..Default::default() },
        ),
    ]
}
