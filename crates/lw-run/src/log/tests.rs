//! Task 0542: the journal lines of a run, read through the real emit path and the real polls.
//! Addresses are documentation ranges and invented names.

use crate::config::Config;
use crate::fs_network_facts::ctx_on;
use crate::model::{EventKind, HostAlertKind, IfaceRole, PathState, Verdict};
use crate::wifi_tasks::{WifiPoll, WifiRead};
use crate::{SurveyEntry, WifiStation};
use std::fmt::{Debug, Write as _};
use std::sync::{Arc, Mutex, OnceLock};
use tracing::field::{Field, Visit};
use tracing::{Level, span};

/// One captured line: its level and its text with all fields.
type Line = (Level, String);

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<Line>>>);

struct Text(String);
impl Visit for Text {
    fn record_debug(&mut self, f: &Field, v: &dyn Debug) {
        let _ = write!(self.0, "{}={v:?} ", f.name());
    }
}

impl tracing::Subscriber for Lines {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn event(&self, e: &tracing::Event<'_>) {
        let mut t = Text(String::new());
        e.record(&mut t);
        self.0.lock().unwrap().push((*e.metadata().level(), t.0));
    }
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

/// Captures the lines of this thread while the guard lives (witnesses: see `tests/log_capture.rs`).
fn capture() -> (Lines, tracing::subscriber::DefaultGuard) {
    static WITNESSES: OnceLock<[tracing::Dispatch; 2]> = OnceLock::new();
    WITNESSES.get_or_init(|| std::array::from_fn(|_| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default())));
    let lines = Lines::default();
    let guard = tracing::subscriber::set_default(lines.clone());
    (lines, guard)
}

impl Lines {
    fn at(&self, level: Level, word: &str) -> Vec<String> {
        self.0.lock().unwrap().iter().filter(|(l, t)| *l == level && t.contains(word)).map(|(_, t)| t.clone()).collect()
    }
    /// The lines at INFO, WARN and ERROR: what `journalctl` shows by default.
    fn visible(&self) -> Vec<String> {
        self.0.lock().unwrap().iter().filter(|(l, _)| *l <= Level::INFO).map(|(_, t)| t.clone()).collect()
    }
}

const HOP: std::net::Ipv4Addr = std::net::Ipv4Addr::new(198, 51, 100, 7);

fn state(iface: &str, from: PathState, to: PathState) -> EventKind {
    EventKind::StateChange { iface: iface.into(), from, to, prev_duration_s: 5.0 }
}

/// An outage on two paths, a verdict change, a clock jump, a suspend and a host alert go through
/// `Ctx::emit`: one line each, and no address in any line at INFO or above.
#[tokio::test]
async fn an_outage_gives_one_line_at_its_start_and_one_at_its_end_and_no_line_has_an_address() {
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["lo"], Config::default()).await;
    let (lines, _g) = capture();
    ctx.emit(state("eth0", PathState::Ok, PathState::WanDown));
    ctx.emit(state("wlo1", PathState::Ok, PathState::WanDown)); // two paths down at once
    ctx.emit(EventKind::VerdictChange { from: Verdict::AllOk, to: Verdict::InternetProblem, prev_duration_s: 9.0, host_stalled: false });
    ctx.emit(EventKind::ClockJump { wall_delta_s: 3600.0, mono_delta_s: 1.0 });
    ctx.emit(EventKind::SuspendGap { secs: 120.0 });
    ctx.emit(EventKind::HostAlert {
        alert: HostAlertKind::LowMemory,
        detail: "ssid HomeNet at 192.0.2.9".into(),
        iface: None,
        cause: None,
    });
    ctx.emit(state("eth0", PathState::WanDown, PathState::Ok));
    ctx.emit(state("wlo1", PathState::WanDown, PathState::Ok));
    crate::take_isp_hop(&ctx, Some(HOP));

    assert_eq!(lines.at(Level::WARN, "path down").len(), 2, "one WARN per path at the start");
    assert_eq!(lines.at(Level::INFO, "path state changed").len(), 2, "one INFO per path at the end");
    assert_eq!(lines.at(Level::INFO, "verdict changed").len(), 1);
    assert_eq!(lines.at(Level::WARN, "the clock jumped").len(), 1);
    assert_eq!(lines.at(Level::INFO, "suspended").len(), 1);
    assert_eq!(lines.at(Level::WARN, "host alert").len(), 1);
    for l in lines.visible() {
        assert!(!l.contains("198.51.100") && !l.contains("192.0.2") && !l.contains("HomeNet"), "address or name in {l:?}");
    }
    assert_eq!(lines.at(Level::DEBUG, "198.51.100.7").len(), 1, "the hop is at DEBUG");
}

/// A Wi-Fi radio whose reads fail while `failing` is set.
#[derive(Default)]
struct Radio {
    failing: bool,
}

impl WifiRead for Radio {
    fn station(&mut self, iface: &str) -> anyhow::Result<WifiStation> {
        anyhow::ensure!(!self.failing, "driver busy");
        Ok(WifiStation { iface: iface.into(), connected: true, ..Default::default() })
    }
    fn survey(&mut self, _: &str) -> anyhow::Result<Vec<SurveyEntry>> {
        anyhow::ensure!(!self.failing, "survey not supported");
        Ok(Vec::new())
    }
}

/// A driver that fails for many polls: one line when it starts, one when it ends with the count.
#[tokio::test]
async fn a_station_read_that_fails_many_times_gives_one_line_and_one_line_when_it_works_again() {
    let d = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    (cfg.intervals.wifi_s, cfg.intervals.survey_s) = (1, 1);
    let (ctx, _stop) = ctx_on(d.path(), &["lo"], cfg).await;
    ctx.ifaces.add_new(vec![("wlx9".into(), IfaceRole::Wifi)]);
    let (lines, _g) = capture();
    let (mut poll, mut radio) = (WifiPoll::new(&ctx.cfg.intervals), Radio { failing: true });
    for _ in 0..50 {
        poll.round(&ctx, &mut radio);
    }
    assert_eq!(lines.at(Level::WARN, "station read failed").len(), 1, "{:?}", lines.visible());
    assert_eq!(lines.at(Level::WARN, "survey failed").len(), 1);
    radio.failing = false;
    poll.round(&ctx, &mut radio);
    poll.round(&ctx, &mut radio);
    let back = lines.at(Level::INFO, "station read works again");
    assert_eq!(back.len(), 1, "{:?}", lines.visible());
    assert!(back[0].contains("failed_polls=50"), "{back:?}");
}

/// The rule: a count after every `REPEAT_COUNT_EVERY` failures, silence in between.
#[test]
fn the_repeat_rule_counts_every_n_failures_and_says_so_when_it_ends() {
    use super::limits::REPEAT_COUNT_EVERY as N;
    use super::repeats::{Repeats, Step};
    let mut r = Repeats::default();
    assert_eq!(r.step_failed("x", "a"), Step::First);
    for _ in 2..N {
        assert_eq!(r.step_failed("x", "a"), Step::Quiet);
    }
    assert_eq!(r.step_failed("x", "a"), Step::Count(N));
    assert_eq!(r.step_failed("x", "b"), Step::First, "another path has its own state");
    assert_eq!(r.step_ok("x", "a"), Step::Recovered(N));
    assert_eq!(r.step_ok("x", "a"), Step::Quiet);
}

/// A panic line names its cause, its place, its thread and the session.
#[test]
fn a_panic_line_names_the_cause_the_place_and_the_session() {
    let line = super::panic::line_of("lw-heavy", "a.rs:7", "s-test", "disk on fire");
    assert!(
        line.contains("disk on fire") && line.contains("session s-test") && line.contains("a.rs:7") && line.contains("lw-heavy"),
        "{line}"
    );
}

/// Task 0546: a panic text from an `unwrap` can hold addresses of the home network. The line has
/// none, and the words around them stay. Hard cases: IPv4 with a port, IPv6 in brackets, a MAC,
/// a word that is only hex digits, a number.
#[test]
fn a_panic_line_holds_no_address() {
    let cause = "ip:192.0.2.1 and [192.0.2.1] and core::cell::BorrowError; connect 192.0.2.9:443 and [2001:db8::5]:80 and 2001:db8::7, gw 02:00:5e:10:00:01 failed; cafe 42 fe80::1%wlo1";
    let line = super::panic::line_of("lw-heavy", "a.rs:7", "s-test", cause);
    assert!(line.contains("core::cell::BorrowError"), "{line}");
    for part in ["192.0.2", "2001:db8", "02:00:5e", "fe80::1"] {
        assert!(!line.contains(part), "{part} in {line}");
    }
    assert!(line.contains("connect") && line.contains("failed") && line.contains("cafe 42") && line.contains("%wlo1"), "{line}");
}

/// Task 0546: the line of a stopped task names the session by its time stamp. The id ends with
/// the point (`_kitchen-wifi`), a place in the home. Hard cases: an id with a point and an id
/// without one (`stamp`).
#[tokio::test]
async fn the_task_stopped_line_has_the_session_time_stamp_and_no_point() {
    let d = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(d.path(), &["lo"], Config::default()).await;
    let meta = serde_json::json!({"v": 1, "session": "20261201T101010Z_kitchen-wifi", "started": "2026-12-01T10:10:10Z",
        "host": "h", "version": "0", "config": {}, "point": "kitchen-wifi", "label": "Sofa corner"});
    ctx.live.update(|s| s.session = serde_json::from_value(meta).ok());
    let (lines, _g) = capture();
    let run = crate::supervise("probe", ctx, |_| async { Err::<(), _>(anyhow::anyhow!("cannot reach 192.0.2.9:53")) });
    let _ = tokio::time::timeout(std::time::Duration::from_millis(300), run).await;
    let stopped = lines.at(Level::ERROR, "task stopped");
    assert_eq!(stopped.len(), 1, "{:?}", lines.visible());
    assert!(stopped[0].contains("20261201T101010Z"), "{stopped:?}");
    assert!(!stopped[0].contains("kitchen"), "{stopped:?}");
    assert!(stopped[0].contains("cannot reach") && !stopped[0].contains("192.0.2"), "an error text has no address: {stopped:?}");
    assert_eq!(super::stamp("20261201T101010Z"), "20261201T101010Z");
    assert_eq!(super::stamp("20261201T101010Z-2"), "20261201T101010Z-2");
    assert_eq!(super::stamp("20261201T101010Z_kitchen_wifi"), "20261201T101010Z");
}

/// Task 0546: an interface that goes away and returns starts a new run of failures: the first
/// failure logs again, and the old count is not reported. Hard cases: it fails, goes away, returns
/// and fails; it fails, goes away, returns and works; an interface that is still polled keeps its count.
#[test]
fn an_interface_that_goes_away_and_returns_logs_its_state_again() {
    use super::limits::REPEAT_IDLE;
    use super::repeats::{Repeats, Step};
    let t0 = std::time::Duration::ZERO;
    let later = t0 + REPEAT_IDLE + std::time::Duration::from_secs(1);
    let mut r = Repeats::default();
    assert_eq!(r.step_failed_at("x", "usb0", t0), Step::First);
    assert_eq!(r.step_failed_at("x", "usb0", t0), Step::Quiet);
    assert_eq!(r.step_failed_at("x", "usb0", later), Step::First, "it was gone: a new first failure");
    assert_eq!(r.step_failed_at("x", "usb1", t0), Step::First);
    assert_eq!(r.step_ok_at("x", "usb1", later), Step::Quiet, "gone, then works: no old count");
    assert_eq!(r.step_failed_at("x", "wlo1", t0), Step::First);
    let polled = t0 + REPEAT_IDLE / 2;
    assert_eq!(r.step_failed_at("x", "wlo1", polled), Step::Quiet);
    assert_eq!(r.step_ok_at("x", "wlo1", polled + REPEAT_IDLE / 2), Step::Recovered(2), "still there: the count stays");
}
