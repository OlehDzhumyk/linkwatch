//! Task 0525: the report says when the router of a path did not answer our probes, so its layer is
//! not measured. The line is a limit: it changes no verdict and no count.

use super::*;

/// What the gateway probe of one tick gave.
#[derive(Clone, Copy, PartialEq)]
enum Gw {
    Answers,
    Silent,
    /// No probe was sent, or an old session without the field.
    NoField,
}

/// `n` ticks of `iface` from second `from`, with the state `state` and the gateway result `gw`.
fn push(a: &mut Analyzer, iface: &str, from: i64, n: i64, state: PathState, gw: Gw) {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    for i in from..from + n {
        let role = if iface == "eth0" { IfaceRole::Ethernet } else { IfaceRole::Wifi };
        let Record::Sample(mut s) = samp(iface, role, state, 1.0) else { unreachable!() };
        s.gw = match gw {
            Gw::Answers => Some(ProbeResult::ok(1.0)),
            Gw::Silent => Some(ProbeResult::fail("timeout")),
            Gw::NoField => None,
        };
        a.push(&env(t0 + Duration::seconds(i), Record::Sample(s)));
    }
}

/// The report of the ticks (path, count, state, gateway); the parts of one path follow each other.
fn run(parts: &[(&str, i64, PathState, Gw)]) -> Report {
    let mut a = Analyzer::new(Opts::default());
    let mut at: BTreeMap<&str, i64> = BTreeMap::new();
    for &(iface, n, state, gw) in parts {
        let from = at.entry(iface).or_default();
        push(&mut a, iface, *from, n, state, gw);
        *from += n;
    }
    a.finish(&[])
}

/// The limit line: with some replies it says which probes `n` leaves out.
fn line(iface: &str, ok: u64, n: u64) -> String {
    let (counted, some) = if ok == 0 {
        ("", "do not answer such probes")
    } else {
        (" (probes that neither the router nor the internet answered are not counted)", "answer only a part of such probes")
    };
    format!(
        "- {iface}: the router answered {ok} of {n} probes{counted}, so the router layer of this path is not measured. On this path, linkwatch cannot tell a fault of the router from a fault beyond it. Some routers {some}; that alone is no fault."
    )
}

#[test]
fn the_report_names_each_path_whose_router_layer_is_not_measured() {
    use Gw::{Answers, NoField, Silent};
    use PathState::{LanDown, NoIp, Ok, WanDown};
    // (case, ticks, limit lines, headline code)
    let rows: Vec<(&str, Vec<_>, Vec<String>, &str)> = vec![
        ("no reply in the session", vec![("eth0", 600, Ok, Silent)], vec![line("eth0", 0, 600)], "gateway_silent"),
        (
            "two paths, one silent",
            vec![("eth0", 600, Ok, Answers), ("wlo1", 600, Ok, Silent)],
            vec![line("wlo1", 0, 600)],
            "gateway_silent",
        ),
        (
            "replies in under half of the ticks",
            vec![("eth0", 299, Ok, Answers), ("eth0", 301, Ok, Silent)],
            vec![line("eth0", 299, 600)],
            "gateway_silent",
        ),
        ("replies in half of the ticks", vec![("eth0", 300, Ok, Answers), ("eth0", 300, Ok, Silent)], vec![], "single_clean"),
        // The path was down too, so the lost replies are the outage and not the habit of a router.
        (
            "an outage of more than half of the session",
            vec![("eth0", 100, Ok, Answers), ("eth0", 500, LanDown, Silent)],
            vec![],
            "single_health",
        ),
        (
            "some replies and an outage: its probes are not in the count",
            vec![("eth0", 100, Ok, Answers), ("eth0", 300, Ok, Silent), ("eth0", 100, WanDown, Silent)],
            vec![line("eth0", 100, 400)],
            "single_health",
        ),
        ("4 ticks, no reply", vec![("eth0", 4, Ok, Silent)], vec![], "single_clean"),
        ("5 ticks, no reply", vec![("eth0", 5, Ok, Silent)], vec![line("eth0", 0, 5)], "gateway_silent"),
        ("29 ticks, one reply", vec![("eth0", 1, Ok, Answers), ("eth0", 28, Ok, Silent)], vec![], "single_clean"),
        ("30 ticks, one reply", vec![("eth0", 1, Ok, Answers), ("eth0", 29, Ok, Silent)], vec![line("eth0", 1, 30)], "gateway_silent"),
        ("no gateway probe in the data", vec![("eth0", 600, Ok, NoField)], vec![], "single_clean"),
        ("no default route, or IPv6 only", vec![("eth0", 600, NoIp, NoField)], vec![], "nothing_measured"),
        (
            "a silent router and an outage beyond it",
            vec![("eth0", 300, Ok, Silent), ("eth0", 60, WanDown, Silent), ("eth0", 240, Ok, Silent)],
            vec![line("eth0", 0, 600)],
            "single_health",
        ),
    ];
    for (case, ticks, want, code) in rows {
        let mut r = run(&ticks);
        let md = to_markdown(&r);
        let got: Vec<&str> = md.lines().filter(|l| l.contains("the router answered")).collect();
        assert_eq!(got, want, "{case}");
        assert_eq!(crate::verdict::headline(&r, None).code, code, "{case}");
        // A limit line only: without it the report counts and judges the same.
        assert!(r.episodes.iter().all(|e| e.finding.blinded.iter().all(|b| b.by != attribution::BlindCause::GatewaySilent)), "{case}");
        assert_eq!(r.inconclusive_incidents, 0, "{case}");
        r.session_blinds.retain(|b| b.by == attribution::BlindCause::GatewaySilent);
        assert_eq!(r.session_blinds.len(), want.len(), "{case}");
    }
}
