//! Task 0763, review r1 f2 to f4: names that are also a part of an address, a time or a word of
//! linkwatch. The names of `default_level` are long and distinct, so they cannot find this.

use super::*;
use crate::redact::Redactor;

/// A session of the point `point` on the computer `host`, on the Wi-Fi network `ssid`.
fn named(point: &str, host: &str, ssid: &str) -> SessionResult {
    let mut s = mk_session("s1", "s1", Some(point), 8.0, vec![mk_iface("wlo1", IfaceRole::Wifi, 97.0, 1, None, None)], vec![]);
    let m = s.meta.as_mut().unwrap();
    m.host = host.into();
    let (iface, ssid) = ("wlo1".into(), Some(ssid.into()));
    m.targets = vec![PathTarget { iface, role: IfaceRole::Wifi, gateway_ip: None, gateway_mac: None, subnet: None, ssid }];
    s
}

fn strict(sessions: &[SessionResult]) -> Redactor {
    Redactor::new(RedactionLevel::Strict, sessions)
}

/// f2. An address or a MAC with a stored name in it leaves as one hidden value: the result is the
/// one of a home without such names.
#[test]
fn a_short_name_does_not_open_an_address() {
    let (no_names, mut found) = (strict(&[]), Vec::new());
    for (point, host, ssid) in [("12", "cafe", "Zebra"), ("10", "fe", "02"), ("Home", "168", "77"), ("Zebra", "192.168", "ca:fe")] {
        let names = strict(&[named(point, host, ssid)]);
        for value in [
            "192.168.77.12",
            "10.0.0.10",
            "10.12.77.0/24",
            "02:ca:fe:10:12:77",
            "02-CA-FE-10-12-77",
            "02ca.fe10.1277",
            "fe80::12:cafe",
            "fe80::cafe%eth0",
            "2001:db8:cafe:10::12",
            "fd12:10:77::168/64",
        ] {
            for raw in [format!("lost {value} again"), format!("({value})"), format!("gw={value}, {value}:80")] {
                let (got, want) = (names.free_text(&raw), no_names.free_text(&raw));
                if got != want {
                    found.push(format!("{point}/{host}/{ssid}: {raw} -> {got}, not {want}"));
                }
            }
        }
    }
    assert!(found.is_empty(), "{} rows:\n{}", found.len(), found.join("\n"));
}

/// f2. A Wi-Fi name with a space goes whole, also with another name inside it, beside an address
/// or cut by one; a name beside an address goes and the address too.
#[test]
fn a_name_is_hidden_whole_beside_and_across_other_values() {
    // (point, host, Wi-Fi name, the text, the text in a strict pack)
    let rows = [
        ("Home", "cafe", "Cafe Home 5G", "joined Cafe Home 5G at Home", "joined [hidden-ssid] at [point]"),
        ("Home", "cafe", "Zebra", "ssid Cafe Home 5G, then Home", "ssid [hidden-ssid], then [point]"),
        ("Home", "cafe", "Zebra", "SSID: \"My Home 12\" on cafe", "SSID: \"[hidden-ssid]\" on [host]"),
        ("Home", "cafe", "Zebra", "ssid=Pat-Home-5G signal=-50", "ssid=[hidden-ssid] signal=-50"),
        ("12", "cafe", "Net 12", "Net 12, room 12: ok", "[hidden-ssid], room [point]: ok"),
        ("Home", "cafe", "Net 10", "Net 10.0.0.1 is lost", "[hidden-ssid] is lost"),
        ("Home", "cafe", "Zebra", "cafe-10.0.0.1 and Home:10.0.0.1", "[host]-192.0.2.1 and [point]:192.0.2.1"),
        ("fe-10", "cafe", "Zebra", "fe-10.0.0.1, cafe:10.0.0.1", "[point], [host]:192.0.2.1"),
        ("12", "cafe", "Zebra", "12 192.168.77.12 cafe", "[point] 192.0.2.10 [host]"),
        ("SSID", "cafe", "Zebra", "ssid Wombat Net", "[point] [hidden-ssid]"),
    ];
    let wrong: Vec<String> = rows
        .iter()
        .map(|(point, host, ssid, raw, want)| (raw, want, strict(&[named(point, host, ssid)]).free_text(raw)))
        .filter(|(_, want, got)| got != *want)
        .map(|(raw, want, got)| format!("{raw} -> {got}, not {want}"))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The pack of one session whose context quotes `line` of the router, with an alert of the
/// computer and three security events.
fn pack_of(s: &SessionResult, line: &str, lang: SupportLang) -> SupportPack {
    let at = DateTime::from_timestamp(1_800_003_600, 0).unwrap();
    let mut ep = mk_ep("wlo1", IfaceRole::Wifi, at, 90, PathState::LanDown, Verdict::WifiProblem, IncidentOrigin::Network, false);
    let clock = "clock lost NTP synchronization (spoils: cross-device compare and router-log matching)";
    ep.context_msg = vec![
        lw_model::msg!("c_router_log", "router log: {prio} {line}", prio = "critical", line = line),
        lw_model::msg!("c_host", "{at} host alert ({alert}): {detail}", at = "10:12:10", alert = "clock_unsynced", detail = clock),
    ];
    let mut s = s.clone();
    s.report.episodes = vec![ep];
    s.report.security_events = vec![
        "12-10 10:12:10 [high] gateway_mac_change (wlo1): gateway 192.168.77.12 MAC changed from 02:ca:fe:10:12:77 to 02:ca:fe:12:10:77"
            .into(),
        "12-10 10:12:10 [medium] evil_twin (wlo1): unknown BSSID 02:ca:fe:10:12:77 (ch Some(10), Some(-12) dBm) advertising our SSID \
         \"Zebra \\\"Fish\\\" 12\""
            .into(),
        "12-10 10:12:10 [high] dns_mismatch (wlo1): DNS 192.168.77.12 returned non-public IP 10.0.0.10 for cafe.example".into(),
    ];
    let input = SupportInput { sessions: std::slice::from_ref(&s), site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { audience: Audience::Isp, lang, ..Default::default() })
}

/// f3. Only the text of another device goes through the names. The times, the labels and the
/// sentences of linkwatch are the ones of a home without such names.
#[test]
fn a_name_does_not_change_the_words_and_times_of_linkwatch() {
    let plain = named("Lynx", "narwhal", "Zebra \"Fish\" 12");
    for lang in [SupportLang::En, SupportLang::Uk] {
        let want = pack_of(&plain, "T3 timeout", lang);
        for name in ["12", "10", "Router", "Home", "gateway", "log", "critical", "журнал", "clock", "MAC", "wlo1", "high", "unknown"]
        {
            for (point, host) in [(name, "narwhal"), ("Lynx", name)] {
                let got = pack_of(&named(point, host, "Zebra \"Fish\" 12"), "T3 timeout", lang);
                assert_eq!(got.security_notes, want.security_notes, "{point} {host} {lang:?}");
                assert_eq!(got.incidents[0].detail, want.incidents[0].detail, "{point} {host} {lang:?}");
            }
        }
        let all = want.security_notes.join("\n");
        assert_eq!(all.matches("12-10 10:12:10 [").count(), 3, "{all}");
        assert!(["77.12", "10:12:77", "Zebra", "Fish"].iter().all(|v| !all.contains(v)), "{all}");
        let label = if lang == SupportLang::En { "router log: critical " } else { "журнал роутера: critical " };
        // The words of the router and the domain of a DNS answer are not of linkwatch.
        let got = pack_of(&named("Router", "cafe", "log 12"), "Router cafe on log 12 (192.168.77.12)", lang);
        let detail = &got.incidents[0].detail;
        assert!(detail.contains(&format!("{label}[point] [host] on [hidden-ssid] (192.0.2.")), "{detail}");
        assert!(got.security_notes.iter().any(|n| n.ends_with(" for [host].example")), "{:?}", got.security_notes);
    }
}

/// The note of a session that the network opened names the session before by its id, and an id
/// ends with its point (`lw_run::session_choice::network_note`). That session is not in the pack,
/// so its point is no stored name.
#[test]
fn a_session_id_in_a_note_keeps_only_its_time_stamp() {
    let names = strict(&[named("Study", "narwhal", "Zebra")]);
    for (id, stamp) in [
        ("20261201T101010Z_Lynx_Attic", "20261201T101010Z"),
        ("20261201T101010Z_room-12", "20261201T101010Z"),
        ("20261201T101010Z", "20261201T101010Z"),
        ("20261201T101010Z-2", "20261201T101010Z-2"),
    ] {
        let note = |id: &str| format!("network differs from session {id}: path wlo1, SSID");
        assert_eq!(names.free_text(&note(id)), note(stamp));
        let standard = Redactor::new(RedactionLevel::Standard, &[]);
        assert_eq!(standard.free_text(&note(id)), note(id), "standard shows the points");
    }
}

/// What a strict pack writes for a value, the longest first: the words for a name, and for an
/// address or the MAC of [`TEXTS`] the text of the masker.
const MARKERS: &[&str] = &[
    "[hidden-ssid]",
    "[point]",
    "[host]",
    "2001:db8:1::10",
    "2001:db8:1::",
    "2001:db8::10",
    "2001:db8::",
    "198.51.100.0",
    "198.51.100.1",
    "192.0.2.10",
    "192.0.2.0",
    "192.0.2.1",
    "02:ca:fe:xx:xx:xx",
    "02-ca-fe-xx-xx-xx",
    "02ca.fexx.xxxx",
];

/// The rows of the reviews r1 and r2, and the forms around them.
const TEXTS: &[&str] = &[
    "cafe::open failed",
    "in room::12 and room::12::open",
    "12::open, Home::12, open::cafe::12",
    "fe80::cafe",
    "fe80::cafe%cafe is up",
    "::1%cafe and ::12 and 12::",
    "lost 192.168.77.12 at 10:12:10",
    "10.12.77.0/24 via 10.0.0.10:12",
    "02:ca:fe:10:12:77 and 02-CA-FE-10-12-77",
    "02ca.fe10.1277 on 12",
    "12.10.0.0.1 and v12.10",
    "Net 10.0.0.1 is lost, Net 10 too",
    "fe-10.0.0.1, cafe:10.0.0.1, 10.0.0.1-cafe",
    "ssid Cafe Home 5G, then Home",
    "SSID: \"My Home 12\" on cafe",
    "ssid=Pat-Home-5G signal=-12 ROUTER home",
    "joined Cafe Home 5G at Home, router 12",
];

const NAMES: &[&str] = &[
    "12",
    "10",
    "24",
    "77",
    "02",
    "fe",
    "cafe",
    "fe80",
    "open",
    "room",
    "Home",
    "Router",
    "SSID",
    "::12",
    "fe-10",
    "room::12",
    "10.0.0.1",
    "Net 10",
    "Cafe Home 5G",
];

/// `name` stands in `text` as a word of its own, in any letter case. The texts are ASCII.
fn has_word(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_ascii_lowercase(), name.to_ascii_lowercase());
    let joins = |edge: Option<char>, next: Option<char>| edge.zip(next).is_some_and(|(_, n)| n.is_ascii_alphanumeric());
    text.match_indices(&name).any(|(at, _)| {
        !joins(name.chars().next(), text[..at].chars().next_back())
            && !joins(name.chars().next_back(), text[at + name.len()..].chars().next())
    })
}

/// Review r2 f1. The property: outside the markers no stored name is left as a word, whatever
/// stands beside it.
#[test]
fn no_stored_name_is_left_outside_a_marker() {
    let mut left = Vec::new();
    for text in TEXTS {
        for name in NAMES {
            for s in [named(name, "narwhal", "Zebra"), named("Lynx", name, "Zebra"), named("Lynx", "narwhal", name)] {
                let got = strict(&[s]).free_text(text);
                let bare = MARKERS.iter().fold(got.clone(), |t, marker| t.replace(marker, "\u{1}"));
                if has_word(&bare, name) {
                    left.push(format!("{name}: {text} -> {got}"));
                }
            }
        }
    }
    assert!(left.is_empty(), "{} left:\n{}", left.len(), left.join("\n"));
}

/// Review r2 f2. A router log line with no text of the router is a line of linkwatch only.
#[test]
fn an_empty_foreign_text_leaves_the_line_as_it_is() {
    for lang in [SupportLang::En, SupportLang::Uk] {
        let want = pack_of(&named("Lynx", "narwhal", "Zebra"), "", lang).incidents[0].detail.clone();
        for name in ["Router", "log", "critical", "журнал"] {
            let got = pack_of(&named(name, "narwhal", "Zebra"), "", lang).incidents[0].detail.clone();
            assert_eq!(got, want, "{name} {lang:?}");
        }
    }
}
