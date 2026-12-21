//! Task 0542: the journal lines of a run, read through the real emit path and the real polls.
//! Addresses are documentation ranges and invented names.

use super::capture::{Lines, capture};
use crate::config::Config;
use crate::fs_network_facts::ctx_on;
use crate::model::{EventKind, HostAlertKind, IfaceRole, PathState, Verdict};
use crate::wifi_tasks::{WifiPoll, WifiRead};
use crate::{SurveyEntry, WifiStation};
use tracing::Level;

/// The text of the lines at `level` that hold `word`.
fn at(lines: &Lines, level: Level, word: &str) -> Vec<String> {
    lines.lines().into_iter().filter(|(l, t)| *l == level && t.contains(word)).map(|(_, t)| t).collect()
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

    assert_eq!(at(&lines, Level::WARN, "path down").len(), 2, "one WARN per path at the start");
    assert_eq!(at(&lines, Level::INFO, "path state changed").len(), 2, "one INFO per path at the end");
    assert_eq!(at(&lines, Level::INFO, "verdict changed").len(), 1);
    assert_eq!(at(&lines, Level::WARN, "the clock jumped").len(), 1);
    assert_eq!(at(&lines, Level::INFO, "suspended").len(), 1);
    assert_eq!(at(&lines, Level::WARN, "host alert").len(), 1);
    for l in lines.visible() {
        assert!(!l.contains("198.51.100") && !l.contains("192.0.2") && !l.contains("HomeNet"), "address or name in {l:?}");
    }
    assert_eq!(at(&lines, Level::DEBUG, "198.51.100.7").len(), 1, "the hop is at DEBUG");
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
    assert_eq!(at(&lines, Level::WARN, "station read failed").len(), 1, "{:?}", lines.visible());
    assert_eq!(at(&lines, Level::WARN, "survey failed").len(), 1);
    radio.failing = false;
    poll.round(&ctx, &mut radio);
    poll.round(&ctx, &mut radio);
    let back = at(&lines, Level::INFO, "station read works again");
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
/// none, and the words around them stay. Task 0553: the masker is `lw_model::mask_text`; its table
/// holds the forms. Hard cases here: a range, an address after a hex word or a key with a colon,
/// before `-eth0`, in brackets, with a port, IPv6 with a zone, a MAC, `core::cell`, a hex word, a
/// number.
#[test]
fn a_panic_line_holds_no_address() {
    let rows = [
        ("192.0.2.1-192.0.2.9", "[hidden]-[hidden]"),
        ("cafe:192.0.2.1", "cafe:[hidden]"),
        ("192.0.2.1-eth0", "[hidden]-eth0"),
        ("ip:192.0.2.1", "ip:[hidden]"),
        ("[192.0.2.1]", "[[hidden]]"),
        ("connect 192.0.2.9:443 failed", "connect [hidden]:443 failed"),
        ("[2001:db8::5]:80 and 2001:db8::7, gw", "[[hidden]]:80 and [hidden], gw"),
        ("gw 02:00:5e:10:00:01 failed; cafe 42", "gw [hidden] failed; cafe 42"),
        ("fe80::1%wlo1", "[hidden]%wlo1"),
        ("already borrowed: core::cell::BorrowError", "already borrowed: core::cell::BorrowError"),
    ];
    let failed: Vec<String> = rows
        .iter()
        .map(|(cause, want)| (super::panic::line_of("lw-heavy", "a.rs:7", "s-test", cause), want))
        .filter(|(line, want)| !line.ends_with(&format!("(session s-test): {want}")))
        .map(|(line, want)| format!("{line}\n  want {want}"))
        .collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Task 0546: the line of a stopped task names the session by its time stamp. The id ends with
/// the point (`_kitchen-wifi`), a place in the home. Hard cases of the stamp:
/// `lw_store::session_id` tests.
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
    let stopped = at(&lines, Level::ERROR, "task stopped");
    assert_eq!(stopped.len(), 1, "{:?}", lines.visible());
    assert!(stopped[0].contains("20261201T101010Z"), "{stopped:?}");
    assert!(!stopped[0].contains("kitchen"), "{stopped:?}");
    assert!(stopped[0].contains("cannot reach") && !stopped[0].contains("192.0.2"), "an error text has no address: {stopped:?}");
}

/// Task 0552 (review 0546 r1 f4): a path that the poll no longer has goes out of the repeat table
/// in that round; a return starts a new run of failures. No clock: polls a day apart (86400 s, the
/// longest period) lose no line. Hard cases: it fails, goes away, returns and fails; it fails, goes
/// away, returns and works; a path that stays keeps its count (the 50-poll test above).
#[tokio::test]
async fn a_path_that_goes_away_and_returns_logs_its_state_again() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut cfg = Config::default();
    (cfg.intervals.wifi_s, cfg.intervals.survey_s) = (86_400, 86_400);
    // Two runs of paths: with the USB stick (`wlx9`) and without it (`wlx8` only).
    let (with, _s1) = ctx_on(da.path(), &["lo"], cfg.clone()).await;
    let (without, _s2) = ctx_on(db.path(), &["lo"], cfg).await;
    with.ifaces.add_new(vec![("wlx9".into(), IfaceRole::Wifi)]);
    without.ifaces.add_new(vec![("wlx8".into(), IfaceRole::Wifi)]);
    let (lines, _g) = capture();
    let (mut poll, mut radio) = (WifiPoll::new(&with.cfg.intervals), Radio { failing: true });
    poll.round(&with, &mut radio);
    poll.round(&without, &mut radio);
    poll.round(&with, &mut radio);
    let failed = |iface: &str| at(&lines, Level::WARN, "station read failed").iter().filter(|l| l.contains(iface)).count();
    assert_eq!(failed("wlx9"), 2, "gone, back and failing: a new first line: {:?}", lines.visible());
    poll.round(&without, &mut radio);
    radio.failing = false;
    poll.round(&with, &mut radio);
    let back = |iface: &str| at(&lines, Level::INFO, "station read works again").iter().filter(|l| l.contains(iface)).count();
    assert_eq!(back("wlx9"), 0, "gone, back and working: no old count: {:?}", lines.visible());
    radio.failing = true;
    poll.round(&with, &mut radio);
    radio.failing = false;
    poll.round(&with, &mut radio);
    assert_eq!(back("wlx9"), 1, "a day between two polls: the line is there: {:?}", lines.visible());
}
