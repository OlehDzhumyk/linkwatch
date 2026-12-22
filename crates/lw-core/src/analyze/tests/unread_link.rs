//! Ticks whose link nobody read, and paths with only ticks without a result (task 0628;
//! docs/design/platform-signals.md 5.1, docs/design/not-measured-time.md 2). No platform writes them
//! yet, so the samples come from here.
use super::cross_path_time::tick;
use super::*;
use crate::analyze::reclassify::Reclassifier;

/// The sample of `iface` at second `at`. `g`: good. `f`: the internet fails, the gateway and the ISP hop answer.
/// `l`: the gateway and the internet fail. `d`: no carrier. `u`: a read link, but no internet probe was measured. `G`, `F`, `U`: the same as
/// `g`, `f`, `u` with an unread link. ` `: no tick. The state is the one that the live loop records.
fn second(at: i64, iface: &str, role: IfaceRole, what: char) -> Option<Envelope> {
    let mut e = tick(at, iface, role, matches!(what, 'f' | 'F' | 'l' | 'd'));
    let Record::Sample(s) = &mut e.rec else { unreachable!() };
    match what {
        ' ' => return None,
        'd' => {
            s.link = Some(LinkState { present: true, up: true, ..Default::default() });
            (s.gw, s.isp, s.net, s.state) = (None, None, MultiResult::default(), PathState::LinkDown);
        }
        'l' => (s.gw, s.isp, s.state) = (Some(ProbeResult::fail("timeout")), None, PathState::LanDown),
        'u' | 'U' => (s.net, s.state) = (MultiResult::default(), PathState::Unknown),
        'F' => (s.isp, s.state) = (Some(ProbeResult::ok(5.0)), PathState::Unknown),
        _ => s.isp = Some(ProbeResult::ok(5.0)),
    }
    if what.is_uppercase() {
        (s.link, s.rx_delta, s.tx_delta) = (None, None, None);
    }
    Some(e)
}

/// One session: seconds of `eth0` and `wlo1`, one letter for each ([`second`]).
fn session(eth: &str, wifi: &str) -> Vec<Envelope> {
    let path = |iface, role, ticks: &str| (0..).zip(ticks.chars()).filter_map(move |(i, c)| second(i, iface, role, c)).collect::<Vec<_>>();
    let mut v = path("eth0", IfaceRole::Ethernet, eth);
    v.extend(path("wlo1", IfaceRole::Wifi, wifi));
    v.sort_by_key(|e| e.ts);
    v
}

fn report(ticks: &[Envelope]) -> Report {
    let mut a = Analyzer::new(Opts::default());
    ticks.iter().for_each(|e| a.push(e));
    a.finish(&[])
}

fn wifi_causes(r: &Report) -> Vec<(Verdict, bool)> {
    r.episodes.iter().filter(|e| e.iface == "wlo1").map(|e| (e.cause, e.one_path)).collect()
}

/// Case 15 of 4.5 and rule 5 of 5.1: the Wi-Fi loses the internet for 10 s while its gateway answers. A
/// good cable makes it a Wi-Fi fault. A cable that nobody knows is no witness: the Wi-Fi is alone.
#[test]
fn a_cable_that_nobody_knows_does_not_put_the_fault_on_the_wifi() {
    let (wifi_fault, alone) = ((Verdict::WifiProblem, false), (Verdict::InternetProblem, true));
    let rows = [
        ("good", "gggggggggg", wifi_fault),
        ("unread, the probes answer", "GGGGGGGGGG", wifi_fault),
        ("case 15: unread, the probes fail", "FFFFFFFFFF", alone),
        ("one blind tick, the others good", "ggggFggggg", alone),
        ("a link that was read, no probe was measured", "uuuuuuuuuu", alone),
        ("unread, no probe was measured", "UUUUUUUUUU", alone),
        ("one measured tick, the others without a result", "uuuuguuuuu", wifi_fault),
    ];
    for (case, cable, want) in rows {
        let around = "g".repeat(60);
        let ticks = session(&format!("{around}{cable}{around}"), &format!("{around}ffffffffff{around}"));
        assert_eq!(wifi_causes(&report(&ticks)), [want], "{case}");
    }
}

/// The facts of one path that a tick without a result must not change.
#[derive(Debug, PartialEq)]
struct Facts {
    availability: String,
    /// Episodes and micro-drops.
    outages: usize,
    measured: u64,
    no_result_s: u64,
    /// Ticks and bad ticks of the hour row.
    hour: (u64, f64),
}

fn facts(r: &Report, iface: &str) -> Facts {
    let i = r.ifaces.iter().find(|i| i.iface == iface).expect("the path");
    Facts {
        availability: format!("{:.2}", i.availability_pct),
        outages: r.episodes.iter().filter(|e| e.iface == iface).count(),
        measured: i.ticks,
        no_result_s: i.coverage.no_result_s,
        hour: i.hours.first().map_or((0, 0.0), |h| (h.ticks, h.loss_pct)),
    }
}

/// A blind tick is no outage, no good time and no tick of the hour row. The replay of the session
/// (`--reclassify`) gives the same states, also from the state that an old rule would have written.
#[test]
fn a_blind_tick_is_no_outage_and_no_good_time_recorded_and_reclassified() {
    let g = |n: usize| "g".repeat(n);
    let row = |availability: &str, outages, measured, no_result_s, loss| Facts {
        availability: availability.into(),
        outages,
        measured,
        no_result_s,
        hour: (measured, loss),
    };
    let rows = [
        ("one blind tick", format!("{}F{}", g(50), g(49)), row("100.00", 0, 99, 1, 0.0)),
        ("a long blind run", format!("{}{}{}", g(50), "F".repeat(50), g(50)), row("100.00", 0, 100, 50, 0.0)),
        ("a bad and a blind run", format!("{}{}{}", g(80), "f".repeat(20), "F".repeat(100)), row("80.00", 1, 100, 100, 20.0)),
        ("unread and good", "G".repeat(100), row("100.00", 0, 100, 0, 0.0)),
    ];
    for (case, wifi, want) in rows {
        let live = session("", &wifi);
        assert_eq!(facts(&report(&live), "wlo1"), want, "{case}, recorded");
        let mut rc = Reclassifier::new(crate::model::Classify::default());
        for e in &live {
            let mut old = e.clone();
            if let Record::Sample(s) = &mut old.rec {
                s.state = PathState::LanDown;
            }
            rc.apply(&mut old);
            let state = |e: &Envelope| match &e.rec {
                Record::Sample(s) => s.state,
                other => panic!("{other:?}"),
            };
            assert_eq!(state(&old), state(e), "{case} at {}", e.ts);
        }
    }
}

/// A path whose state nobody could read is not healthy, and nobody saw that it had no link: the
/// headline and the finding of the path say that the state was not read. The wired path of the rows
/// is `eth0`; an empty column is no path.
#[test]
fn a_path_that_nobody_could_read_is_not_healthy_and_not_unplugged() {
    let n = |c: &str, n: usize| c.repeat(n);
    let blind_after = format!("{}{}", n("g", 60), n("F", 7200));
    let incident = format!("{}{}{}", n("g", 300), n("l", 30), n("g", 270));
    // (case, cable, Wi-Fi, headline, the paths that the report says were not read)
    let rows: [(&str, String, String, &str, &[&str]); 10] = [
        ("A: one blind path", n("", 0), n("F", 300), "nothing_read", &["wlo1"]),
        ("B: two blind paths", n("F", 300), n("F", 300), "nothing_read", &["eth0", "wlo1"]),
        ("C: a good minute, then two blind hours", n("", 0), blind_after, "little_read", &[]),
        ("D: a Wi-Fi with an incident, a blind cable", n("F", 600), incident.clone(), "single_health", &["eth0"]),
        ("Linux: a read link, no probe was measured", n("", 0), n("u", 300), "nothing_read", &["wlo1"]),
        ("an unread link, no probe was sent", n("", 0), n("U", 300), "nothing_read", &["wlo1"]),
        ("a blind path and a cable without carrier", n("d", 300), n("F", 300), "nothing_read", &["wlo1"]),
        ("half of the time blind", n("", 0), format!("{}{}", n("g", 300), n("F", 300)), "single_clean", &[]),
        ("no carrier at all", n("d", 300), n("", 0), "nothing_measured", &[]),
        ("a Wi-Fi with an incident, a cable without carrier", n("d", 600), incident, "single_health_no_link", &[]),
    ];
    let mut wrong = Vec::new();
    for (case, cable, wifi, headline, not_read) in rows {
        let r = report(&session(&cable, &wifi));
        let of = |code: &str| r.findings_msg.iter().filter(|m| m.code == code).map(|m| m.args["iface"].clone()).collect::<Vec<_>>();
        let unplugged: &[&str] = if cable.starts_with('d') { &["eth0"] } else { &[] };
        let got = (crate::verdict::headline(&r, None).code, of("f_not_read"), of("f_never_link"), of("f_no_addr"));
        let names = |v: &[&str]| v.iter().map(ToString::to_string).collect::<Vec<_>>();
        let want = (headline, names(not_read), names(unplugged), vec![]);
        if got != want {
            wrong.push(format!("{case}: {got:?}, want {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "(headline, not read, never had link, no address)\n{}", wrong.join("\n"));
}

/// A session with only blind ticks has no measured time: nobody may read it as "100 %".
#[test]
fn a_session_with_only_blind_ticks_has_no_measured_time() {
    let r = report(&session("", &"F".repeat(300)));
    let i = &r.ifaces[0];
    assert_eq!((i.ticks, i.had_link, r.episodes.len()), (0, false, 0));
    assert_eq!((i.coverage.measured_s, i.coverage.no_result_s), (0, 300));
}

/// An outage goes on over blind ticks: they are no recovery, so its start does not move. A good tick
/// ends it.
#[test]
fn a_blind_run_does_not_end_an_outage() {
    let start = |between: &str| {
        let wifi = format!("{}{}{between}{}", "g".repeat(100), "f".repeat(20), "f".repeat(20));
        report(&session("", &wifi)).outage_start.map(|t| t.timestamp() - 1_800_000_000)
    };
    assert_eq!(start(&"F".repeat(60)), Some(100));
    assert_eq!(start(&"G".repeat(60)), Some(180));
}

/// Before its first link in the run a Wi-Fi without carrier has no outage. A blind tick does not say
/// that it had link; an answer does.
#[test]
fn a_blind_tick_gives_a_wifi_no_link() {
    let down = "d".repeat(60);
    for (case, first, outages) in [("blind", "F", 0), ("answered", "G", 1)] {
        let r = report(&session("", &format!("{}{down}", first.repeat(30))));
        assert_eq!(r.episodes.len(), outages, "{case}: {:#?}", r.episodes);
    }
}

/// Bytes that nobody read are not 0 bytes and not a load: an outage does not get the blame of our own
/// traffic, and the packets still show it.
#[test]
fn unread_bytes_show_no_own_traffic() {
    let own = |bytes: Option<u64>, packets: Option<u64>| {
        let mut ticks = session("", &"G".repeat(60));
        for e in &mut ticks {
            if let Record::Sample(s) = &mut e.rec {
                (s.rx_delta, s.tx_delta, s.pkt_delta) = (bytes, bytes.map(|_| 0), packets);
            }
        }
        report(&ticks).ifaces[0].self_traffic_s
    };
    assert_eq!(own(Some(500_000_000), None), 60.0);
    assert_eq!(own(None, None), 0.0);
    assert_eq!(own(None, Some(5_000_000)), 60.0);
}
