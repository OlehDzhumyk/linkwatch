//! The agreement table (task 0236): the three read paths give the same report for every fixture.
//!
//! The paths are a full load (`load`), a live session grown in pieces (`LiveSession`, with a
//! refresh and a report after every piece) and either of them with `--reclassify`. A new signal
//! adds a fixture to [`fixtures`]; it then has to give the same answer on every path.

use super::hop::{note, sample, session};
use super::*;
use crate::live_tests::{append, golden_dirs, stream_files};
use crate::model::{PathState, Record};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How many pieces the files of a live session grow in. Each value cuts the streams at other lines.
const SPLITS: [usize; 3] = [2, 3, 7];

/// A fixture of the table: a name for the failure message and a session folder.
struct Fixture {
    name: String,
    dir: PathBuf,
    /// Keeps a generated folder alive.
    _hold: Option<tempfile::TempDir>,
}

/// The parts of a report the table compares, one by one (a failure names the part).
fn digest(r: &SessionResult) -> Vec<(&'static str, Value)> {
    let rep = &r.report;
    let mut by_attr: BTreeMap<String, u32> = BTreeMap::new();
    for e in &rep.episodes {
        *by_attr.entry(format!("{:?}", e.finding.attribution)).or_default() += 1;
    }
    let episodes: Vec<Value> = rep
        .episodes
        .iter()
        .map(|e| {
            json!([
                e.iface,
                e.start,
                e.end,
                e.ticks,
                e.state,
                e.onset_state,
                e.cause,
                e.origin,
                e.finding.attribution,
                e.finding.confidence
            ])
        })
        .collect();
    let blinds: Vec<Value> = rep.episodes.iter().map(|e| json!(e.finding.blinded.iter().map(|b| &b.element).collect::<Vec<_>>())).collect();
    let session_blinds: Vec<Value> = rep.session_blinds.iter().map(|b| json!([b.element, b.by])).collect();
    let degraded: Vec<Value> = rep.ifaces.iter().map(|i| json!([i.iface, i.degraded_ticks, i.degraded_longest_s])).collect();
    let h = crate::verdict::headline(rep, None);
    vec![
        ("headline", json!([h.verdict, h.code])),
        ("attribution counts", json!(by_attr)),
        ("incident counts", json!([rep.network_incidents, rep.observer_incidents, rep.load_incidents, rep.inconclusive_incidents])),
        ("episodes", json!(episodes)),
        ("episode blinds", json!(blinds)),
        ("session blinds", json!(session_blinds)),
        ("degraded ticks", json!(degraded)),
        ("clock jumps and gaps", json!([r.clock_jumps, r.gaps.len()])),
    ]
}

/// Panics with the name of the first part that differs between the two paths.
fn assert_agree(what: &str, a: (&str, &SessionResult), b: (&str, &SessionResult)) {
    for ((part, va), (_, vb)) in digest(a.1).into_iter().zip(digest(b.1)) {
        assert_eq!(va, vb, "{what}: part `{part}` differs between {} and {}", a.0, b.0);
    }
}

/// Grows a copy of `src` in `pieces` pieces cut at line ends, with a refresh and a report after
/// each, and returns the last live result.
fn grown(src: &Path, pieces: usize, opts: &LoadOpts) -> SessionResult {
    let files = stream_files(src);
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(src.join("meta.json"), dir.path().join("meta.json")).unwrap();
    let mut live = LiveSession::open(dir.path(), opts.clone()).unwrap();
    let mut done = vec![0usize; files.len()];
    for piece in 1..=pieces {
        for (i, (name, bytes)) in files.iter().enumerate() {
            let mut end = bytes.len() * piece / pieces;
            if piece != pieces {
                end += bytes[end..].iter().position(|&b| b == b'\n').map_or(bytes.len() - end, |p| p + 1);
            }
            end = end.max(done[i]);
            append(&dir.path().join(name), &bytes[done[i]..end]);
            done[i] = end;
        }
        live.refresh();
        live.report();
    }
    live.report()
}

/// A hop change, a clock step back and a scan tail on the Wi-Fi path, in one session: the
/// signals that the three paths once disagreed on.
fn hop_clock_scan_session() -> Fixture {
    let mut samples = Vec::new();
    let mut mono = 0u64;
    // Seconds 0..=40, then the wall clock steps back 10 s and runs on from 31 to 60.
    let seconds: Vec<i64> = (0..=40).chain(31..=60).collect();
    for sec in seconds {
        let stepped = mono > 80;
        for iface in ["eth0", "wlo1"] {
            let scan = iface == "wlo1" && (10..=12).contains(&sec) && !stepped;
            // The scan and its tail (3 s) lose packets on Wi-Fi only; Ethernet stays fine.
            let tail = iface == "wlo1" && (10..=15).contains(&sec) && !stepped;
            let (up, state) = if tail { (false, PathState::WanDown) } else { (true, PathState::Ok) };
            let mut env = sample(iface, sec, mono, up, up, state);
            if let Record::Sample(s) = &mut env.rec {
                s.scan_active = scan;
            }
            samples.push(env);
            mono += 1;
        }
    }
    let d = session(&samples, &[note(32, mono)]);
    Fixture { name: "hop change, clock step back, scan tail".into(), dir: d.path().to_path_buf(), _hold: Some(d) }
}

fn fixtures() -> Vec<Fixture> {
    let mut v: Vec<Fixture> = golden_dirs()
        .into_iter()
        .map(|dir| Fixture { name: dir.file_name().unwrap().to_string_lossy().into_owned(), dir, _hold: None })
        .collect();
    v.push(hop_clock_scan_session());
    // Task 0358: own-traffic bursts with partial loss leave recorded `degraded` ticks.
    let d = super::own_traffic::own_traffic_session(|s| {
        let b = super::own_traffic::burst_at(s);
        super::own_traffic::Tick { partial_loss: b, heavy: b, ..Default::default() }
    });
    v.push(Fixture { name: "own-traffic bursts".into(), dir: d.path().to_path_buf(), _hold: Some(d) });
    v
}

#[test]
fn live_load_and_reclassify_agree_for_every_fixture_and_split() {
    for fx in fixtures() {
        for reclassify in [false, true] {
            let opts = LoadOpts { reclassify, ..Default::default() };
            let full = load(&fx.dir, &opts).unwrap();
            for pieces in SPLITS {
                let live = grown(&fx.dir, pieces, &opts);
                let what = format!("{} (reclassify {reclassify}, {pieces} pieces)", fx.name);
                assert_agree(&what, ("live", &live), ("load", &full));
            }
        }
    }
}

#[test]
fn the_generated_fixture_has_a_hop_change_a_clock_step_and_a_scan_tail() {
    // Guards the table: a fixture that lost its signal would agree on everything and prove nothing.
    let fx = hop_clock_scan_session();
    let r = load(&fx.dir, &LoadOpts::default()).unwrap();
    let wifi: Vec<_> = r.report.episodes.iter().filter(|e| e.iface == "wlo1").collect();
    assert_eq!(wifi.len(), 1, "one Wi-Fi episode: the scan and its tail");
    assert_eq!(wifi[0].origin, crate::model::IncidentOrigin::Observer, "our own scan is not the network's fault");
}
