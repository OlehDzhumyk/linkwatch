//! `LiveSession` must give what `load` gives, whatever the way the files grew: the golden
//! fixtures replayed in steps, a synthetic session written through the real store writer (day
//! rotation, gzip), and hand-made file states (partial line, gzip next to plain, shrunk file).

use super::analysis_tests::golden_tests::snapshot;
use super::*;
use crate::model::*;
use crate::store;
use crate::store::synth::{self, SynthSession};
use chrono::{DateTime, Duration, TimeZone, Utc};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Everything a `SessionResult` holds, as JSON (the report in the rounded golden view).
fn view(r: &SessionResult) -> Value {
    json!({
        "id": r.id,
        "label": r.label,
        "meta": serde_json::to_value(&r.meta).unwrap(),
        "network": serde_json::to_value(&r.network).unwrap(),
        "clock_synced": r.clock_synced,
        "clock_jumps": r.clock_jumps,
        "gaps": r.gaps.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(),
        "report": snapshot(&r.report),
    })
}

/// Fails with the name of the first part that differs.
fn assert_same(live: &mut LiveSession, dir: &Path, opts: &LoadOpts, what: &str) {
    let (a, b) = (view(&live.report()), view(&load(dir, opts).unwrap()));
    if a == b {
        return;
    }
    for (k, va) in a.as_object().unwrap() {
        let vb = &b[k];
        if va != vb {
            let cut = |v: &Value| v.to_string().chars().take(1500).collect::<String>();
            panic!("{what}: part `{k}` differs\n live: {}\n load: {}", cut(va), cut(vb));
        }
    }
    unreachable!();
}

pub(crate) fn stream_files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<(String, Vec<u8>)> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|e| store::parse_stream_file(&e.path()).is_some_and(|f| !f.gz))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), fs::read(e.path()).unwrap()))
        .collect();
    v.sort();
    v
}

pub(crate) fn append(path: &Path, bytes: &[u8]) {
    fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(bytes).unwrap();
}

/// Replays the stream files of `src` into a new folder in `steps` pieces, one piece per file and
/// step (the cuts differ per file, so the streams interleave differently at each step), and checks
/// after every step that a live session equals a full load of what is on disk.
/// With `mid_line`, the cuts fall inside lines: the writer was caught in the middle of a line.
/// A full load then sees a malformed line, so it is compared on the folder cut at the last newline.
fn replay(src: &Path, steps: usize, mid_line: bool, opts: &LoadOpts) {
    let files = stream_files(src);
    let (live_dir, exp_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    for d in [live_dir.path(), exp_dir.path()] {
        fs::copy(src.join("meta.json"), d.join("meta.json")).unwrap();
    }
    let mut live = LiveSession::open(live_dir.path(), opts.clone()).unwrap();
    assert_eq!(live.refresh(), 0, "no stream files yet");
    let mut done = vec![0usize; files.len()];
    for step in 1..=steps {
        for (i, (name, bytes)) in files.iter().enumerate() {
            let mut end = if step == steps { bytes.len() } else { bytes.len() * (step + i % 3) / (steps + 2) };
            if !mid_line && step != steps {
                // To the end of the line.
                end += bytes[end..].iter().position(|&b| b == b'\n').map_or(bytes.len() - end, |p| p + 1);
            }
            end = end.max(done[i]);
            append(&live_dir.path().join(name), &bytes[done[i]..end]);
            done[i] = end;
            let complete = bytes[..end].iter().rposition(|&b| b == b'\n').map_or(0, |p| p + 1);
            fs::write(exp_dir.path().join(name), &bytes[..complete]).unwrap();
        }
        live.refresh();
        assert_same(&mut live, exp_dir.path(), opts, &format!("{} step {step}/{steps}", src.display()));
    }
    assert_eq!(live.refresh(), 0, "nothing new");
    assert_same(&mut live, src, opts, "final state against the source folder");
}

pub(crate) fn golden_dirs() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/golden");
    let mut v: Vec<PathBuf> = fs::read_dir(root).unwrap().flatten().map(|e| e.path()).filter(|p| p.join("meta.json").exists()).collect();
    v.sort();
    assert!(!v.is_empty(), "the committed synthetic fixture is missing");
    v
}

#[test]
fn golden_fixtures_in_steps_equal_a_full_load() {
    for dir in golden_dirs() {
        for reclassify in [false, true] {
            let opts = LoadOpts { reclassify, ..Default::default() };
            replay(&dir, 5, false, &opts);
        }
    }
}

#[test]
fn golden_fixtures_cut_inside_lines_equal_a_full_load_of_the_complete_lines() {
    for dir in golden_dirs() {
        replay(&dir, 4, true, &LoadOpts::default());
    }
}

#[test]
fn the_line_limit_does_not_stop_a_live_session() {
    // A full load with a limit leaves out old lines; a live session takes every line, so it
    // equals a full load without the limit.
    let dir = golden_dirs().remove(0);
    let longest = stream_files(&dir).iter().map(|(_, b)| b.iter().filter(|&&c| c == b'\n').count()).max().unwrap();
    assert!(longest > 500, "the fixture must be longer than the limit: {longest} lines");
    let mut live = LiveSession::open(&dir, LoadOpts { max_lines: Some(500), ..Default::default() }).unwrap();
    live.refresh();
    assert_same(&mut live, &dir, &LoadOpts::default(), "capped options");
}

// ---------- a synthetic session written by the store writer ----------

fn base() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 21, 0, 0).unwrap()
}

const TICK_S: i64 = 30;

fn sample(iface: &str, role: IfaceRole, state: PathState, rtt: f64) -> Record {
    let bad = matches!(state, PathState::LanDown | PathState::IspDown);
    Record::Sample(Sample {
        iface: iface.into(),
        role,
        link: LinkState {
            present: true,
            up: true,
            carrier: true,
            ipv4: Some("192.168.0.20".parse().unwrap()),
            prefix_len: Some(24),
            gateway: Some("192.168.0.1".parse().unwrap()),
            ..Default::default()
        },
        gw: Some(if bad { ProbeResult::fail("timeout") } else { ProbeResult::ok(rtt) }),
        isp: None,
        net: MultiResult { ok: if bad { 0 } else { 3 }, of: 3, rtt_ms: Some(10.0 + rtt) },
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
    })
}

/// Records of tick `i`. Outages on Wi-Fi (every 3rd also on the cable), events, Wi-Fi, host and
/// speed records, a network fingerprint, a clock jump, and a stretch with no samples.
fn tick(i: i64, wifi_was_bad: &mut bool) -> Vec<Record> {
    let mut out = Vec::new();
    let off = i % 97;
    let bad_w = (40..43).contains(&off);
    let line = (i / 97) % 3 == 0;
    if bad_w != *wifi_was_bad {
        *wifi_was_bad = bad_w;
        let (from, to) = if bad_w { (PathState::Ok, PathState::LanDown) } else { (PathState::LanDown, PathState::Ok) };
        out.push(Record::Event(EventKind::StateChange { iface: "wlo1".into(), from, to, prev_duration_s: 100.0 }));
    }
    if !(2000..2100).contains(&i) {
        let w = match (bad_w, line) {
            (true, true) => PathState::IspDown,
            (true, false) => PathState::LanDown,
            _ => PathState::Ok,
        };
        out.push(sample("wlo1", IfaceRole::Wifi, w, 3.0 + (i % 7) as f64));
        out.push(sample("eth0", IfaceRole::Ethernet, if bad_w && line { PathState::IspDown } else { PathState::Ok }, 1.0 + (i % 3) as f64));
    }
    if i % 20 == 0 {
        out.push(Record::Host(HostSample { cpu_pct: Some(10.0 + (i % 13) as f64), clock_synced: Some(i > 600), ..Default::default() }));
        out.push(Record::Wifi(WifiStation {
            iface: "wlo1".into(),
            connected: true,
            bssid: Some(if (i / 20) % 2 == 0 { "AA:00:00:00:00:01" } else { "aa:00:00:00:00:02" }.into()),
            freq_mhz: Some(5180),
            channel: Some(36),
            signal_dbm: Some(-55 - (i % 9) as i32),
            ..Default::default()
        }));
        out.push(Record::ChannelLoad(ChannelLoad {
            iface: "wlo1".into(),
            freq_mhz: 5180,
            busy_pct: 20.0 + (i % 11) as f64,
            rx_pct: 10.0,
            tx_pct: 1.0,
            interval_ms: 10_000,
            ..Default::default()
        }));
    }
    match i {
        150 | 1500 | 3150 => out.push(Record::Event(EventKind::Roam {
            iface: "wlo1".into(),
            from_bssid: Some("aa:00:00:00:00:01".into()),
            to_bssid: Some("aa:00:00:00:00:02".into()),
            not_before: None,
        })),
        211 | 2111 => {
            out.push(Record::Event(EventKind::HostAlert { alert: HostAlertKind::HighCpu, detail: "cpu 95%".into(), iface: None }))
        }
        500 => out.push(Record::Event(EventKind::NetworkInfo {
            fingerprint: NetworkFingerprint {
                gateway_mac: Some("aa:bb:cc:dd:ee:ff".into()),
                bssids: vec!["AA:00:00:00:00:03".into()],
                ..Default::default()
            },
        })),
        900 => out.push(Record::Event(EventKind::ClockJump { wall_delta_s: 5.0, mono_delta_s: 1.0 })),
        2100 => {
            out.push(Record::Event(EventKind::Start { version: "0".into(), gap_s: Some(3000.0), boot_id: "b".into(), prev_boot_id: None }))
        }
        2600 => out.push(Record::Event(EventKind::SuspendGap { secs: 120.0 })),
        400 | 1900 => {
            out.push(Record::Speed(SpeedResult { iface: "wlo1".into(), mbps: Some(90.0 + (i % 7) as f64), ..Default::default() }))
        }
        _ => {}
    }
    out
}

fn synth_meta(session: &str) -> SessionMeta {
    let mut m = synth::meta(session, base());
    m.config = json!({"intervals": {"probe_ms": TICK_S * 1000}});
    m
}

/// 2 days and a half of ticks from 21:00, so the writer rotates twice.
const TICKS: i64 = 2 * 2880 + 1500;

#[test]
fn synthetic_session_written_in_chunks_with_day_rotation_equals_a_full_load() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth_meta("S"), base()).unwrap();
    let opts = LoadOpts::default();
    let mut live = LiveSession::open(s.dir(), opts.clone()).unwrap();
    let mut was_bad = false;
    let chunks = [700, 1400, 1450, 3000, 3100, 4600, TICKS - 1, TICKS];
    let mut next = 0;
    for (n, end) in chunks.into_iter().enumerate() {
        for i in next..end {
            s.write(base() + Duration::seconds(i * TICK_S), tick(i, &mut was_bad));
        }
        next = end;
        // Half of the checks run while gzip may still be going: the files change under the reader.
        if n % 2 == 0 {
            s.wait_compressions();
        }
        let took = live.refresh();
        assert!(took > 0, "chunk {n} has new lines");
        assert_same(&mut live, s.dir(), &opts, &format!("chunk {n}"));
    }
    s.wait_compressions();
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let names: Vec<String> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(names.iter().any(|n| n.ends_with(".jsonl.gz")), "days rotated and were gzipped: {names:?}");
    assert_eq!(live.refresh(), 0);
    assert_same(&mut live, &dir, &opts, "after close");
    let r = live.report();
    assert!(!r.report.episodes.is_empty() && !r.gaps.is_empty() && r.clock_jumps == 1, "the data exercises episodes, gaps and clock jumps");
    assert_eq!(r.clock_synced, Some(false), "one unsynced host sample at the start decides, as in a full load");
    assert!(r.network.bssids.len() >= 3, "{:?}", r.network.bssids);
}

#[test]
fn a_file_that_rotates_between_two_refreshes_is_read_on_from_the_gzip() {
    let d = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(d.path(), &synth_meta("S"), base()).unwrap();
    let opts = LoadOpts::default();
    let mut live = LiveSession::open(s.dir(), opts.clone()).unwrap();
    let mut was_bad = false;
    // 21:00 to 23:30 on day 1: plain files only.
    for i in 0..300 {
        s.write(base() + Duration::seconds(i * TICK_S), tick(i, &mut was_bad));
    }
    live.refresh();
    assert!(!fs::read_dir(s.dir()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".gz")));
    // 23:30 to 01:00: the rest of day 1, then day 2. Day 1 becomes .gz while the cursor stands inside it.
    for i in 300..420 {
        s.write(base() + Duration::seconds(i * TICK_S), tick(i, &mut was_bad));
    }
    s.wait_compressions();
    assert!(fs::read_dir(s.dir()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".gz")), "day 1 was gzipped");
    assert!(live.refresh() > 0);
    assert_same(&mut live, s.dir(), &opts, "after rotation");
    // And on: the cursor is now in the plain file of day 2.
    for i in 420..500 {
        s.write(base() + Duration::seconds(i * TICK_S), tick(i, &mut was_bad));
    }
    live.refresh();
    assert_same(&mut live, s.dir(), &opts, "day 2 after the rotation");
}

#[test]
fn a_restart_on_the_same_day_gives_a_gz_part_and_a_plain_part() {
    // The writer gzipped day 1 at the first start; after a restart a crash left a second plain
    // file for the same day. The reader takes the gzip lines, then the plain ones.
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("S");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("meta.json"), serde_json::to_vec(&synth_meta("S")).unwrap()).unwrap();
    let ev = |seq: u64, sec: i64| {
        let env = Envelope {
            v: 1,
            run: "r".into(),
            seq,
            ts: base() + Duration::seconds(sec),
            mono_ns: 0,
            rec: Record::Event(EventKind::SuspendGap { secs: 10.0 }),
        };
        serde_json::to_string(&env).unwrap() + "\n"
    };
    let gz = |path: &Path, text: &str| {
        let mut e = flate2::write::GzEncoder::new(fs::File::create(path).unwrap(), flate2::Compression::fast());
        e.write_all(text.as_bytes()).unwrap();
        e.finish().unwrap();
    };
    let opts = LoadOpts::default();
    let mut live = LiveSession::open(&dir, opts.clone()).unwrap();
    // Plain file of the day with seq 0..4; the live session reads it.
    let first: String = (0..4).map(|i| ev(i, i as i64)).collect();
    fs::write(dir.join("events-20260301.jsonl"), &first).unwrap();
    live.refresh();
    assert_same(&mut live, &dir, &opts, "plain only");
    // Compression finishes (crash before the plain file was removed): the gzip holds seq 0..4 and
    // 4..6, the plain file still has 0..4. No line may count twice.
    let all: String = (0..6).map(|i| ev(i, i as i64)).collect();
    gz(&dir.join("events-20260301.jsonl.gz"), &all);
    live.refresh();
    assert_same(&mut live, &dir, &opts, "gzip and the same plain file");
    assert_eq!(live.report().gaps.len(), 6);
    // The plain file is removed, a restart writes new lines to a new plain file.
    fs::remove_file(dir.join("events-20260301.jsonl")).unwrap();
    fs::write(dir.join("events-20260301.jsonl"), (6..9).map(|i| ev(i, i as i64)).collect::<String>()).unwrap();
    live.refresh();
    assert_same(&mut live, &dir, &opts, "new plain part after the gzip part");
    assert_eq!(live.report().gaps.len(), 9);
}

/// One clock-jump event line of the session, `seq` seconds after `base()`.
fn jump_line(seq: u64) -> String {
    let e = Envelope {
        v: 1,
        run: "r".into(),
        seq,
        ts: base() + Duration::seconds(seq as i64),
        mono_ns: 0,
        rec: Record::Event(EventKind::ClockJump { wall_delta_s: 1.0, mono_delta_s: 1.0 }),
    };
    serde_json::to_string(&e).unwrap() + "\n"
}

/// A folder with `meta.json`, and a live session on it.
fn open_empty(d: &Path) -> LiveSession {
    fs::write(d.join("meta.json"), serde_json::to_vec(&synth_meta("S")).unwrap()).unwrap();
    LiveSession::open(d, LoadOpts::default()).unwrap()
}

#[test]
fn lines_added_to_an_earlier_day_are_read_in_full_load_order() {
    // A host with no real-time clock restarts with its clock on the day before: the writer then
    // appends to the files of that day, after the reader has gone on to the next day.
    let d = tempfile::tempdir().unwrap();
    let mut live = open_empty(d.path());
    let (day1, day2) = (d.path().join("events-20260301.jsonl"), d.path().join("events-20260302.jsonl"));
    fs::write(&day1, (0..3).map(jump_line).collect::<String>()).unwrap();
    fs::write(&day2, (3..6).map(jump_line).collect::<String>()).unwrap();
    live.refresh();
    assert_eq!(live.report().clock_jumps, 6);
    append(&day1, (6..8).map(jump_line).collect::<String>().as_bytes());
    assert!(live.refresh() > 0, "the day was written to: the session is read again");
    assert_eq!(live.report().clock_jumps, 8);
    assert_same(&mut live, d.path(), &LoadOpts::default(), "lines added to day 1");
    assert_eq!(live.refresh(), 0, "and then it is quiet again");
    // The newest day still grows as before.
    append(&day2, jump_line(8).as_bytes());
    assert_eq!(live.refresh(), 1);
    assert_same(&mut live, d.path(), &LoadOpts::default(), "line added to day 2");
}

#[test]
fn a_new_plain_file_next_to_the_gzip_of_an_earlier_day_is_read() {
    let d = tempfile::tempdir().unwrap();
    let mut live = open_empty(d.path());
    let gz = |path: &Path, text: &str| {
        let mut e = flate2::write::GzEncoder::new(fs::File::create(path).unwrap(), flate2::Compression::fast());
        e.write_all(text.as_bytes()).unwrap();
        e.finish().unwrap();
    };
    gz(&d.path().join("events-20260301.jsonl.gz"), &(0..3).map(jump_line).collect::<String>());
    fs::write(d.path().join("events-20260302.jsonl"), (3..5).map(jump_line).collect::<String>()).unwrap();
    live.refresh();
    assert_eq!(live.report().clock_jumps, 5);
    // The restart on the old day: a new plain file for day 1, next to its gzip.
    fs::write(d.path().join("events-20260301.jsonl"), (5..7).map(jump_line).collect::<String>()).unwrap();
    assert!(live.refresh() > 0);
    assert_eq!(live.report().clock_jumps, 7);
    assert_same(&mut live, d.path(), &LoadOpts::default(), "plain file next to the gzip of day 1");
}

#[test]
fn gzip_of_a_day_that_was_left_is_not_a_change() {
    let d = tempfile::tempdir().unwrap();
    let mut live = open_empty(d.path());
    let day1 = d.path().join("events-20260301.jsonl");
    let text: String = (0..3).map(jump_line).collect();
    fs::write(&day1, &text).unwrap();
    fs::write(d.path().join("events-20260302.jsonl"), (3..5).map(jump_line).collect::<String>()).unwrap();
    live.refresh();
    // The writer compresses day 1 and removes the plain file, as it does after midnight.
    let mut e =
        flate2::write::GzEncoder::new(fs::File::create(d.path().join("events-20260301.jsonl.gz")).unwrap(), flate2::Compression::fast());
    e.write_all(text.as_bytes()).unwrap();
    e.finish().unwrap();
    fs::remove_file(&day1).unwrap();
    assert_eq!(live.refresh(), 0, "the same lines in another file: nothing is read again");
    assert_same(&mut live, d.path(), &LoadOpts::default(), "day 1 gzipped");
    // After the rotation a write to the gzipped day is still seen.
    fs::write(&day1, jump_line(5)).unwrap();
    assert!(live.refresh() > 0);
    assert_same(&mut live, d.path(), &LoadOpts::default(), "write after the gzip");
}

#[test]
fn a_gzip_that_is_half_done_is_not_a_write_to_the_day() {
    // `compress_file` renames the `.gz` into place, and only then removes the `.jsonl`. A refresh
    // between the two steps sees a bigger `.gz` and an unchanged `.jsonl`.
    let d = tempfile::tempdir().unwrap();
    let mut live = open_empty(d.path());
    let day1 = d.path().join("events-20260301.jsonl");
    let text: String = (0..3).map(jump_line).collect();
    fs::write(&day1, &text).unwrap();
    fs::write(d.path().join("events-20260302.jsonl"), (3..5).map(jump_line).collect::<String>()).unwrap();
    live.refresh();
    let mut e =
        flate2::write::GzEncoder::new(fs::File::create(d.path().join("events-20260301.jsonl.gz")).unwrap(), flate2::Compression::fast());
    e.write_all(text.as_bytes()).unwrap();
    e.finish().unwrap();
    assert_eq!(live.refresh(), 0, "both files exist: the same lines, nothing is read again");
    fs::remove_file(&day1).unwrap();
    assert_eq!(live.refresh(), 0, "the gzip is done: still nothing to read");
    assert_same(&mut live, d.path(), &LoadOpts::default(), "day 1 gzipped in two steps");
}

#[test]
fn a_partial_last_line_is_taken_once_it_is_complete() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    fs::write(dir.join("meta.json"), serde_json::to_vec(&synth_meta("S")).unwrap()).unwrap();
    let env = |seq: u64| {
        let e = Envelope {
            v: 1,
            run: "r".into(),
            seq,
            ts: base() + Duration::seconds(seq as i64),
            mono_ns: 0,
            rec: Record::Event(EventKind::ClockJump { wall_delta_s: 1.0, mono_delta_s: 1.0 }),
        };
        serde_json::to_string(&e).unwrap()
    };
    let (a, b) = (env(0), env(1));
    let mut live = LiveSession::open(dir, LoadOpts::default()).unwrap();
    let p = dir.join("events-20260301.jsonl");
    append(&p, format!("{a}\n{}", &b[..20]).as_bytes());
    assert_eq!(live.refresh(), 1);
    assert_eq!(live.report().clock_jumps, 1, "the half line is not read");
    assert!(live.report().report.monitor_gaps.is_empty(), "and not counted as malformed");
    append(&p, format!("{}\n", &b[20..]).as_bytes());
    assert_eq!(live.refresh(), 1);
    assert_eq!(live.report().clock_jumps, 2);
    assert_eq!(live.refresh(), 0);
}

#[test]
fn malformed_lines_are_counted_once() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    fs::write(dir.join("meta.json"), serde_json::to_vec(&synth_meta("S")).unwrap()).unwrap();
    let p = dir.join("events-20260301.jsonl");
    let mut live = LiveSession::open(dir, LoadOpts::default()).unwrap();
    append(&p, b"{not json\n\n");
    live.refresh();
    live.refresh();
    append(&p, b"also bad\n");
    // Task 0237: a line of a newer format version is counted apart, live as in a full load.
    let newer = format!(
        r#"{{"v":{},"run":"r","seq":5,"ts":"2026-03-01T10:00:05.000Z","mono_ns":0,"type":"event","kind":"note","text":"n"}}"#,
        SCHEMA_VERSION + 1
    );
    append(&p, format!("{newer}\n").as_bytes());
    live.refresh();
    let r = live.report();
    assert!(r.report.monitor_gaps.iter().any(|g| g == "2 malformed lines skipped while reading"), "{:?}", r.report.monitor_gaps);
    let note = "1 lines of a newer session format skipped: a newer linkwatch reads them";
    assert!(r.report.monitor_gaps.iter().any(|g| g == note), "{:?}", r.report.monitor_gaps);
    assert_same(&mut live, dir, &LoadOpts::default(), "malformed lines");
}

#[test]
fn a_file_that_shrinks_makes_the_session_start_again() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    fs::write(dir.join("meta.json"), serde_json::to_vec(&synth_meta("S")).unwrap()).unwrap();
    let env = |seq: u64| {
        let e = Envelope {
            v: 1,
            run: "r".into(),
            seq,
            ts: base() + Duration::seconds(seq as i64),
            mono_ns: 0,
            rec: Record::Event(EventKind::ClockJump { wall_delta_s: 1.0, mono_delta_s: 1.0 }),
        };
        serde_json::to_string(&e).unwrap() + "\n"
    };
    let p = dir.join("events-20260301.jsonl");
    fs::write(&p, (0..5).map(env).collect::<String>()).unwrap();
    let mut live = LiveSession::open(dir, LoadOpts::default()).unwrap();
    live.refresh();
    assert_eq!(live.report().clock_jumps, 5);
    fs::write(&p, (0..2).map(env).collect::<String>()).unwrap();
    live.refresh();
    assert_eq!(live.report().clock_jumps, 2);
    assert_same(&mut live, dir, &LoadOpts::default(), "after the file was replaced");
}

#[test]
fn report_can_be_called_again_and_again() {
    let dir = golden_dirs().remove(0);
    let mut live = LiveSession::open(&dir, LoadOpts::default()).unwrap();
    live.refresh();
    let first = view(&live.report());
    for _ in 0..3 {
        assert_eq!(view(&live.report()), first, "a report does not change the state");
    }
}

// ---------- the ISP hop rule (`analyze::hop`) ----------

/// Two paths, 1 s ticks. Hop A answers at 0..=50; discovery notes hop B at 55; B never answers;
/// both paths fail beyond the router at 100..=160. The note must count only for the samples
/// written after it, so the outage has an unseen hop: `upstream_problem`.
fn write_hop_change(s: &mut SynthSession) {
    let hop_sample = |iface: &str, role: IfaceRole, sec: i64| {
        let Record::Sample(mut x) = sample(iface, role, PathState::Ok, 2.0) else { unreachable!() };
        x.isp = Some(if sec <= 50 { ProbeResult::ok(8.0) } else { ProbeResult::fail("timeout") });
        if (100..=160).contains(&sec) {
            x.state = PathState::WanDown;
            x.net = MultiResult { ok: 0, of: 3, rtt_ms: None };
        }
        Record::Sample(x)
    };
    for sec in 0..=170 {
        let at = base() + Duration::seconds(sec);
        if sec == 55 {
            let text = crate::analyze::hop::change_note("198.51.100.9".parse().unwrap(), Some("198.51.100.1".parse().unwrap()));
            s.write(at, vec![Record::Event(EventKind::Note { text })]);
        }
        s.write(at, vec![hop_sample("wlo1", IfaceRole::Wifi, sec), hop_sample("eth0", IfaceRole::Ethernet, sec)]);
    }
}

#[test]
fn a_hop_change_note_counts_from_where_it_was_written_as_in_a_full_load() {
    for reclassify in [false, true] {
        let d = tempfile::tempdir().unwrap();
        let mut meta = synth::meta("H", base());
        meta.config = json!({"intervals": {"probe_ms": 1000}});
        let mut s = SynthSession::create(d.path(), &meta, base()).unwrap();
        write_hop_change(&mut s);
        let opts = LoadOpts { reclassify, ..Default::default() };
        let full = load(s.dir(), &opts).unwrap();
        assert_eq!(full.report.incidents.keys().collect::<Vec<_>>(), ["upstream_problem"], "reclassify {reclassify}");
        // One refresh reads the whole session, as when the web opens a running session.
        let mut live = LiveSession::open(s.dir(), opts.clone()).unwrap();
        assert!(live.refresh() > 0);
        assert_same(&mut live, s.dir(), &opts, &format!("reclassify {reclassify}"));
    }
}

#[test]
fn the_first_refresh_holds_only_the_hop_notes_and_not_the_heartbeats() {
    // A long session has one heartbeat per 10 s: many more events than hop notes.
    let d = tempfile::tempdir().unwrap();
    let mut meta = synth::meta("H", base());
    meta.config = json!({"intervals": {"probe_ms": 1000}});
    let mut s = SynthSession::create(d.path(), &meta, base()).unwrap();
    s.write(base(), (0..500).map(|_| Record::Heartbeat { uptime_s: 1.0 }).collect());
    write_hop_change(&mut s);
    let mut live = LiveSession::open(s.dir(), LoadOpts::default()).unwrap();
    assert!(live.refresh() > 500);
    assert_eq!(live.held_peak, 1, "the one hop note");
    assert_same(&mut live, s.dir(), &LoadOpts::default(), "with heartbeats");
}

/// Task 0331, review round 1 (Q f3, G f2a): the gap of a restart counts from the last line of the
/// run before, in the live tail as in a full load. Run 1 ends with samples after its last event;
/// run 3, after a clock step back, writes lines with an earlier time than the start of run 2.
#[test]
fn a_restart_gap_counts_from_the_last_line_before_it_as_in_a_full_load() {
    let d = tempfile::tempdir().unwrap();
    let mut meta = synth::meta("R", base());
    meta.config = json!({"intervals": {"probe_ms": 1000}});
    fs::write(d.path().join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();
    let line = |run: &str, seq: u64, sec: i64, rec: Record| {
        let env = Envelope { v: 1, run: run.into(), seq, ts: base() + Duration::seconds(sec), mono_ns: 0, rec };
        serde_json::to_string(&env).unwrap() + "\n"
    };
    let start =
        |gap: Option<f64>| Record::Event(EventKind::Start { version: "0".into(), gap_s: gap, boot_id: "b".into(), prev_boot_id: None });
    let note = || Record::Event(EventKind::Note { text: "n".into() });
    let ok = || sample("eth0", IfaceRole::Ethernet, PathState::Ok, 1.0);
    let mut events = line("r1", 0, 0, start(None)) + &line("r1", 1, 1, note());
    let mut samples: String = (2..12).map(|i| line("r1", i, i as i64, ok())).collect();
    // Run 2 starts at +110; its stored gap counts from a heartbeat at +5.
    events += &line("r2", 12, 110, start(Some(105.0)));
    samples += &(13..16).map(|i| line("r2", i, 98 + i as i64, ok())).collect::<String>();
    // Run 3, after a clock step back: its lines have earlier times than the start of run 2.
    events += &(line("r3", 16, 60, start(Some(10.0))) + &line("r3", 17, 61, note()));
    fs::write(d.path().join("events-20260301.jsonl"), events).unwrap();
    fs::write(d.path().join("samples-20260301.jsonl"), samples).unwrap();
    let opts = LoadOpts::default();
    let full = load(d.path(), &opts).unwrap();
    assert!(full.report.monitor_gaps.iter().any(|g| g.ends_with("monitor was not running for 99s")), "{:?}", full.report.monitor_gaps);
    let mut live = LiveSession::open(d.path(), opts.clone()).unwrap();
    assert!(live.refresh() > 0);
    assert_same(&mut live, d.path(), &opts, "one refresh");
}
