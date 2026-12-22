//! Not-measured time and the coverage line (task 0470, docs/design/not-measured-time.md). Time
//! without link, without a result, of an observer fault or without data is neither up nor down:
//! availability counts the measured time only, and the coverage line says what was not measured.
//! One row per hard case of spec section 8; the lab case first.
use super::*;

const T0: i64 = 1_800_000_000;

/// One sample of `iface` at second `at` (fractional) of the session, with the given carrier.
fn tick(iface: &str, role: IfaceRole, state: PathState, carrier: bool, at: f64) -> Envelope {
    let Record::Sample(mut s) = samp(iface, role, state, 2.0) else { unreachable!() };
    s.link.as_mut().expect("a read link").carrier = carrier;
    let ts = DateTime::from_timestamp(T0, 0).unwrap() + Duration::milliseconds((at * 1000.0).round() as i64);
    env(ts, Record::Sample(s))
}

fn report(ticks: impl IntoIterator<Item = Envelope>) -> Report {
    let mut a = Analyzer::new(Opts::default());
    for e in ticks {
        a.push(&e);
    }
    a.finish(&[])
}

/// The args of the coverage finding of `iface`: measured, span, percent, no link, no result,
/// observer, no data. `None` without that finding.
fn coverage_line(r: &Report, iface: &str) -> Option<[String; 7]> {
    let m = r.findings_msg.iter().find(|m| m.code == "f_coverage" && m.args.get("iface").map(String::as_str) == Some(iface))?;
    let arg = |k: &str| m.args.get(k).cloned().unwrap_or_default();
    Some(["measured", "span", "pct", "no_link", "no_result", "observer", "no_data"].map(arg))
}

fn line(parts: [&str; 7]) -> Option<[String; 7]> {
    Some(parts.map(str::to_string))
}

/// The row of `iface` in the `## Coverage` table of the Markdown report.
fn md_row(r: &Report, iface: &str) -> Option<String> {
    let md = to_markdown(r);
    let section = md.split("## Coverage").nth(1)?;
    section.lines().take_while(|l| !l.starts_with("## ")).find(|l| l.starts_with(&format!("| {iface} |"))).map(str::to_string)
}

fn avail(r: &Report, iface: &str) -> String {
    format!("{:.3}", r.ifaces.iter().find(|i| i.iface == iface).expect("iface").availability_pct)
}

/// Spec section 10 item 3: a wired path with 4 h without link (carrier false) and 24 h measured
/// with one bad tick. Availability over the measured time, and the coverage names the 4 h.
#[test]
fn the_lab_case_counts_four_hours_without_link_as_not_measured() {
    const DAY: i64 = 86_400;
    const NO_LINK: i64 = 14_400;
    let ticks = (0..DAY + NO_LINK).map(|i| {
        let down = (DAY / 2..DAY / 2 + NO_LINK).contains(&i);
        let state = if down {
            PathState::LinkDown
        } else if i == 1_000 {
            PathState::WanDown
        } else {
            PathState::Ok
        };
        tick("eth0", IfaceRole::Ethernet, state, !down, i as f64)
    });
    let r = report(ticks);
    assert_eq!(avail(&r, "eth0"), "99.999", "the 4 h without link are not downtime");
    assert_eq!(
        coverage_line(&r, "eth0"),
        line(["24:00:00", "28:00:00", "85", "4:00:00", "0:00:00", "0:00:00", "0:00:00"]),
        "{:#?}",
        r.findings_msg
    );
    assert!(r.findings_msg.iter().all(|m| m.code != "f_no_link"), "f_coverage replaces f_no_link");
    assert_eq!(md_row(&r, "eth0").as_deref(), Some("| eth0 | 24:00:00 | 4:00:00 | 0:00:00 | 0:00:00 | 0:00:00 | 28:00:00 | 85% |"));
}

/// A hard case of spec section 8: the samples, the path to check, its coverage line (`None`: no
/// line) and its Markdown coverage row.
struct Case {
    name: &'static str,
    ticks: fn() -> Vec<Envelope>,
    iface: &'static str,
    line: Option<[&'static str; 7]>,
    md: &'static str,
}

/// Two paths for `n` seconds: eth0 as `eth`, wlo1 as `wifi` (state, carrier) at second `i`.
fn two_paths(n: i64, eth: fn(i64) -> (PathState, bool), wifi: fn(i64) -> (PathState, bool)) -> Vec<Envelope> {
    let mut v = vec![];
    for i in 0..n {
        let (s, c) = eth(i);
        v.push(tick("eth0", IfaceRole::Ethernet, s, c, i as f64));
        let (s, c) = wifi(i);
        v.push(tick("wlo1", IfaceRole::Wifi, s, c, i as f64));
    }
    v
}

fn up(_: i64) -> (PathState, bool) {
    (PathState::Ok, true)
}

/// eth0 without link for 300 s, its no-link ticks with `net.of = of`: 3 in a session before task
/// 0541 (the probes counted as sent), 0 after it.
fn no_link_net_of(of: u8) -> Vec<Envelope> {
    let mut v = two_paths(300, |_| (PathState::LinkDown, false), up);
    for e in &mut v {
        if let Record::Sample(s) = &mut e.rec
            && s.iface == "eth0"
        {
            s.net = MultiResult { ok: 0, of, rtt_ms: None, host_ms: None };
        }
    }
    v
}

const CASES: [Case; 9] = [
    Case {
        name: "an old session (before task 0541): a no-link tick with net of 3 is no link, not loss",
        ticks: || no_link_net_of(3),
        iface: "eth0",
        line: Some(["0:00:00", "0:05:00", "0", "0:05:00", "0:00:00", "0:00:00", "0:00:00"]),
        md: "| eth0 | 0:00:00 | 0:05:00 | 0:00:00 | 0:00:00 | 0:00:00 | 0:05:00 | 0% |",
    },
    Case {
        name: "a session after task 0541: a no-link tick with net of 0, the same coverage",
        ticks: || no_link_net_of(0),
        iface: "eth0",
        line: Some(["0:00:00", "0:05:00", "0", "0:05:00", "0:00:00", "0:00:00", "0:00:00"]),
        md: "| eth0 | 0:00:00 | 0:05:00 | 0:00:00 | 0:00:00 | 0:00:00 | 0:05:00 | 0% |",
    },
    Case {
        name: "a path with only no-link time",
        ticks: || two_paths(300, |_| (PathState::LinkDown, false), up),
        iface: "eth0",
        line: Some(["0:00:00", "0:05:00", "0", "0:05:00", "0:00:00", "0:00:00", "0:00:00"]),
        md: "| eth0 | 0:00:00 | 0:05:00 | 0:00:00 | 0:00:00 | 0:00:00 | 0:05:00 | 0% |",
    },
    Case {
        name: "a Wi-Fi that loses association after it had link is measured and down",
        ticks: || two_paths(400, up, |i| if i < 100 { (PathState::Ok, true) } else { (PathState::LinkDown, false) }),
        iface: "wlo1",
        line: None,
        md: "| wlo1 | 0:06:40 | 0:00:00 | 0:00:00 | 0:00:00 | 0:00:00 | 0:06:40 | 100% |",
    },
    Case {
        name: "a Wi-Fi that never associated has no link for all its time",
        ticks: || two_paths(400, up, |_| (PathState::LinkDown, false)),
        iface: "wlo1",
        line: Some(["0:00:00", "0:06:40", "0", "0:06:40", "0:00:00", "0:00:00", "0:00:00"]),
        md: "| wlo1 | 0:00:00 | 0:06:40 | 0:00:00 | 0:00:00 | 0:00:00 | 0:06:40 | 0% |",
    },
    Case {
        name: "the service stopped for 2 h inside the session",
        ticks: || {
            let mut v = two_paths(600, up, up);
            let later: Vec<Envelope> = two_paths(600, up, up)
                .into_iter()
                .map(|mut e| {
                    e.ts += Duration::seconds(600 + 7200);
                    e.run = "r2".into();
                    e
                })
                .collect();
            v.extend(later);
            v
        },
        iface: "wlo1",
        line: Some(["0:20:00", "2:20:00", "14", "0:00:00", "0:00:00", "0:00:00", "2:00:00"]),
        md: "| wlo1 | 0:20:00 | 0:00:00 | 0:00:00 | 0:00:00 | 2:00:00 | 2:20:00 | 14% |",
    },
    Case {
        name: "a clock step forward of 1 h in one run",
        ticks: || {
            two_paths(600, up, up)
                .into_iter()
                .map(|mut e| {
                    if e.ts >= DateTime::from_timestamp(T0 + 300, 0).unwrap() {
                        e.ts += Duration::seconds(3600);
                    }
                    e
                })
                .collect()
        },
        iface: "eth0",
        line: Some(["0:10:00", "1:10:00", "14", "0:00:00", "0:00:00", "0:00:00", "1:00:00"]),
        md: "| eth0 | 0:10:00 | 0:00:00 | 0:00:00 | 0:00:00 | 1:00:00 | 1:10:00 | 14% |",
    },
    Case {
        name: "ticks without a probe result are not measured and never good",
        ticks: || two_paths(600, |i| (if i < 120 { PathState::Unknown } else { PathState::Ok }, true), up),
        iface: "eth0",
        line: Some(["0:08:00", "0:10:00", "80", "0:00:00", "0:02:00", "0:00:00", "0:00:00"]),
        md: "| eth0 | 0:08:00 | 0:00:00 | 0:02:00 | 0:00:00 | 0:00:00 | 0:10:00 | 80% |",
    },
    Case {
        name: "tick jitter: 1000 ticks of 1.02 s; the rest is no data, below the note limit",
        ticks: || (0..1000).map(|i| tick("eth0", IfaceRole::Ethernet, PathState::Ok, true, i as f64 * 1.02)).collect(),
        iface: "eth0",
        line: None,
        md: "| eth0 | 0:16:40 | 0:00:00 | 0:00:00 | 0:00:00 | 0:00:20 | 0:17:00 | 98% |",
    },
];

#[test]
fn every_hard_case_of_the_spec_has_its_coverage() {
    let mut wrong = vec![];
    for c in &CASES {
        let r = report((c.ticks)());
        let want = c.line.map(|l| l.map(str::to_string));
        let got = coverage_line(&r, c.iface);
        if got != want {
            wrong.push(format!("{}: line {got:?}, want {want:?}", c.name));
        }
        let row = md_row(&r, c.iface);
        if row.as_deref() != Some(c.md) {
            wrong.push(format!("{}: row {row:?}, want {:?}", c.name, c.md));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Spec section 3.2: a path without a measured tick keeps its finding, next to the coverage line.
#[test]
fn a_path_that_never_had_link_keeps_its_finding() {
    let r = report((CASES[2].ticks)());
    let codes: Vec<&str> =
        r.findings_msg.iter().filter(|m| m.args.get("iface").map(String::as_str) == Some("eth0")).map(|m| m.code.as_str()).collect();
    assert!(codes.contains(&"f_never_link") && codes.contains(&"f_coverage"), "{codes:?}");
}

/// Spec section 2.1 and 3.1: losing Wi-Fi association after link is downtime, so availability
/// counts it (here 100 of 400 s up).
#[test]
fn a_wifi_that_lost_association_is_down_in_availability() {
    let r = report((CASES[3].ticks)());
    assert_eq!(avail(&r, "wlo1"), "25.000");
}
