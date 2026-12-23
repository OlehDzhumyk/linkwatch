//! A link that nobody read (`Sample::link` is `None`, task 0628; docs/design/platform-signals.md 5.1).
//! The rows are the state table of the task: the instant state, the hold, and who is a witness.
use super::*;

/// A sample without a read link and without traffic counters.
fn unread(gw: bool, isp: bool, net: u8) -> Sample {
    Sample { link: None, rx_delta: None, tx_delta: None, ..sample(gw, isp, net) }
}
fn no_carrier() -> Sample {
    let mut s = sample(false, false, 0);
    (link_of(&mut s).carrier, link_of(&mut s).ipv4, link_of(&mut s).gateway) = (false, None, None);
    s
}
fn sec(n: i64) -> chrono::DateTime<chrono::Utc> {
    t0() + chrono::Duration::seconds(n)
}

/// Rules 1 and 2 of 5.1: an answer gives the normal state; failed probes give no state, also when the
/// gateway answers or fails, because the probes can have failed with the link.
#[test]
fn an_unread_link_is_never_an_outage_and_an_answer_counts_as_usual() {
    let tcp = |mut s: Sample, ok: u8| {
        s.tcp = Some(MultiResult { ok, of: 2, rtt_ms: None, host_ms: None });
        s
    };
    let no_probe = |mut s: Sample| {
        s.net = MultiResult::default();
        s
    };
    let failed_dns = ProbeResult::fail("timeout");
    // (case, the sample, the DNS memory, the state, blind, carrier)
    type Row<'a> = (&'a str, Sample, Option<&'a ProbeResult>, PathState, bool, Option<bool>);
    let rows: [Row; 10] = [
        ("internet answers", unread(true, true, 3), None, PathState::Ok, false, Some(true)),
        ("the router ignores ping", unread(false, true, 3), None, PathState::Ok, false, Some(true)),
        ("only TCP answers", tcp(unread(true, true, 0), 1), None, PathState::Ok, false, Some(true)),
        ("internet answers, DNS does not", unread(true, true, 3), Some(&failed_dns), PathState::DnsDown, false, Some(true)),
        ("everything fails", unread(false, false, 0), None, PathState::Unknown, true, None),
        ("the gateway answers", unread(true, false, 0), None, PathState::Unknown, true, None),
        ("the ISP hop answers", unread(true, true, 0), None, PathState::Unknown, true, None),
        ("TCP fails too", tcp(unread(true, true, 0), 0), None, PathState::Unknown, true, None),
        ("no internet probe", no_probe(unread(true, true, 0)), None, PathState::Unknown, false, None),
        ("a read link, everything fails", sample(false, false, 0), None, PathState::LanDown, false, Some(true)),
    ];
    for (case, s, dns, state, blind, carrier) in rows {
        assert_eq!(instant_state(&s, true, dns, true), state, "{case}");
        assert_eq!((is_blind(&s), carrier_of(&s)), (blind, carrier), "{case}");
    }
}

/// The shown state after each tick, one letter for each: `o` good, `L` `lan_down`, `D` `link_down`,
/// `?` `unknown`. The ticks: `g` good, `f` the internet and the router fail, `d` no carrier; `G` and
/// `F` the same as `g` and `f` with a link that nobody read. The hold is 3 `Unknown` ticks.
fn shown(role: IfaceRole, ticks: &str) -> String {
    let mut c = PathClassifier::new(cfg(), t0()).with_unknown_hold(3);
    let letter = |(i, t): (i64, char)| {
        let s = match t {
            'g' => sample(true, true, 3),
            'f' => sample(false, false, 0),
            'G' => unread(true, true, 3),
            'F' => unread(false, false, 0),
            _ => no_carrier(),
        };
        c.feed(&Sample { role, ..s }, true, sec(i));
        match c.state() {
            PathState::Ok | PathState::Degraded => 'o',
            PathState::LanDown => 'L',
            PathState::LinkDown => 'D',
            PathState::Unknown => '?',
            other => panic!("{other:?}"),
        }
    };
    (0..).zip(ticks.chars()).map(letter).collect()
}

/// Rule 3 of 5.1: a short run of blind ticks holds the state, a longer one is `unknown`. It is never an
/// outage and never a recovery.
#[test]
fn the_hold_over_blind_ticks_opens_no_outage_and_is_no_recovery() {
    let rows = [
        ("one blind tick between good ticks", "gggFggg", "ooooooo"),
        ("blind ticks after good ones", "gggFFFF", "ooooo??"),
        ("an unread link with good probes", "gggGGGG", "ooooooo"),
        ("an open outage, a short blind run, the outage goes on", "gfffFFff", "oooLLLLL"),
        ("an open outage, a long blind run, the link again", "gfffFFFFggg", "oooLLL????o"),
        ("a recovery with the link still unread", "gfffFGGG", "oooLLLLo"),
        ("the whole session is blind", "FFFFFF", "??????"),
        ("good, then unread, then no carrier", "ggGGddd", "ooooooD"),
    ];
    for role in [IfaceRole::Wifi, IfaceRole::Ethernet] {
        for (case, ticks, want) in rows {
            assert_eq!(shown(role, ticks), want, "{case}, {role:?}");
        }
    }
}

/// Row 6: a blind tick does not say that a Wi-Fi had link. A later `link_down` before its first link is
/// still "no link", so the evidence counts no outage; after an answer it is one.
#[test]
fn a_blind_tick_gives_a_wifi_no_link_in_the_run() {
    for (case, first, outage) in [("blind", unread(false, false, 0), false), ("answered", unread(true, true, 3), true)] {
        let mut c = PathClassifier::new(cfg(), t0());
        c.feed(&first, true, sec(0));
        c.feed(&no_carrier(), true, sec(1));
        assert_eq!(c.outage_run().is_some(), outage, "{case}");
    }
}

/// A link that nobody read is no link loss: failed queries before it still count for `dns_down`.
#[test]
fn only_a_read_link_without_carrier_clears_the_dns_memory() {
    let dns_failed = |s: Sample| Sample { dns: Some(ProbeResult::fail("timeout")), ..s };
    for (case, between, want) in [("unread", unread(true, true, 3), PathState::DnsDown), ("no carrier", no_carrier(), PathState::Ok)] {
        let mut c = PathClassifier::new(cfg(), t0());
        for i in 0..5 {
            c.feed(&dns_failed(sample(true, true, 3)), true, sec(i));
        }
        assert_eq!(c.feed(&sample(true, true, 3), true, sec(5)).0, PathState::DnsDown, "precondition");
        c.feed(&between, true, sec(6));
        assert_eq!(c.feed(&sample(true, true, 3), true, sec(7)).0, want, "{case}");
    }
}

/// Case 15 of 4.5, live, in the hold: Ethernet still shows its good state, but its link is unread and its
/// probes fail. "Ethernet is good" would put the fault on the Wi-Fi.
#[test]
fn a_blind_path_is_no_witness_in_the_hold() {
    let at = |role, state, blind| VerdictPath { blind, ..VerdictPath::new(role, state) };
    let wifi = |state| at(IfaceRole::Wifi, state, false);
    let eth = |state, blind| at(IfaceRole::Ethernet, state, blind);
    let proven = |p| VerdictPath { gateway: FULL, ..p };
    use PathState::{IspDown, LanDown, Ok, WanDown};
    // (case, the paths, the verdict, one path alone)
    let rows = [
        ("Ethernet is measured and good", vec![wifi(LanDown), eth(Ok, false)], Verdict::WifiProblem, false),
        ("case 15: Ethernet holds a good state", vec![wifi(LanDown), eth(Ok, true)], Verdict::SinglePath, true),
        ("the other way round", vec![at(IfaceRole::Wifi, Ok, true), eth(LanDown, false)], Verdict::SinglePath, true),
        ("a held outage stays open", vec![proven(wifi(WanDown)), proven(eth(IspDown, true))], Verdict::LineProblem, false),
        ("a held outage against a good path", vec![wifi(Ok), eth(LanDown, true)], Verdict::WiredProblem, false),
        ("nothing fails", vec![wifi(Ok), eth(Ok, true)], Verdict::AllOk, false),
        ("each path is blind", vec![at(IfaceRole::Wifi, Ok, true), eth(Ok, true)], Verdict::AllOk, false),
        ("a third path is a witness", vec![wifi(LanDown), eth(Ok, true), eth(Ok, false)], Verdict::WifiProblem, false),
    ];
    for (case, paths, want, alone) in rows {
        assert_eq!((verdict_of(&paths, true), one_path(&paths)), (want, alone), "{case}");
    }
}

/// An unread link changes nothing in who takes part: each path stays as its last known carrier left it.
#[test]
fn an_unknown_carrier_keeps_the_part_of_a_path() {
    let w = limits::WIRED_LINK_LOSS_WINDOW_S;
    let (up, down, unknown) = (Some(true), Some(false), None);
    // (case, role, the ticks (second, carrier), takes part after the last)
    let rows = [
        ("never known", IfaceRole::Ethernet, vec![(0, unknown), (1, unknown)], false),
        ("a cable with link", IfaceRole::Ethernet, vec![(0, up), (1, unknown), (w + 9, unknown)], true),
        ("a cable long out", IfaceRole::Ethernet, vec![(0, up), (w + 1, down), (w + 2, unknown)], false),
        ("a Wi-Fi before its first link", IfaceRole::Wifi, vec![(0, down), (1, unknown), (2, down)], false),
        ("a Wi-Fi that lost its link", IfaceRole::Wifi, vec![(0, up), (1, down), (2, unknown)], true),
    ];
    for (case, role, ticks, want) in rows {
        let mut m = VerdictMember::default();
        ticks.iter().for_each(|&(at, carrier)| {
            m.note(role, carrier, sec(at));
        });
        assert_eq!(m.takes_part(), want, "{case}");
    }
}
