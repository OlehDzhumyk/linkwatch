//! Task 0763: a pack for the provider or the landlord is `strict` when the caller names no level.
//! Each row plants one kind of private value in every place of a session that a pack reads.

mod short_names;

use super::*;
use crate::model::PathTarget;
use crate::session::evidence::marks::MarkRow;

const READERS: [Audience; 2] = [Audience::Isp, Audience::Landlord];
const LANGS: [SupportLang; 2] = [SupportLang::En, SupportLang::Uk];

/// A value as a person or a machine wrote it, and the parts that must not leave.
struct Plant {
    what: &'static str,
    value: &'static str,
    parts: &'static [&'static str],
}

const PLANTS: &[Plant] = &[
    Plant { what: "IPv4 private", value: "192.168.77.13", parts: &["192.168.77", "77.13"] },
    Plant { what: "IPv4 public", value: "203.0.113.77", parts: &["203.0.113"] },
    Plant { what: "IPv4 CGNAT", value: "100.72.9.14", parts: &["100.72", "9.14"] },
    Plant { what: "IPv6 global", value: "2001:db8:51::77", parts: &["2001:db8:51", "::77"] },
    Plant { what: "IPv6 link-local", value: "fe80::1c2d:3eff:fe4f:5a6b", parts: &["1c2d", "fe4f:5a6b"] },
    Plant { what: "IPv6 ULA", value: "fd12:3456:789a::99", parts: &["3456:789a", "::99"] },
    Plant { what: "MAC", value: "02:00:5e:a1:b2:c3", parts: &["a1:b2:c3"] },
    Plant { what: "Wi-Fi name", value: "Quokkanet", parts: &["Quokka", "quokka"] },
    Plant { what: "Wi-Fi name with spaces", value: "Zebra Fish Tank", parts: &["Zebra", "Fish Tank"] },
    Plant { what: "Wi-Fi name with quotes", value: "Pat's \"Wombat\" & Co", parts: &["Wombat", "Pat's", "Pat&"] },
    Plant { what: "Wi-Fi name in Cyrillic", value: "Мережа Жирафа", parts: &["Жираф"] },
    Plant { what: "host name", value: "narwhal-pc", parts: &["narwhal"] },
    Plant { what: "point name", value: "Lynx Attic", parts: &["Lynx", "Attic"] },
    Plant { what: "point name in Cyrillic", value: "Кімната Борсука", parts: &["Борсук"] },
];

impl Plant {
    /// A name. A text that linkwatch makes holds none, except the name of a session.
    fn is_name(&self) -> bool {
        ["Wi-Fi", "host", "point"].iter().any(|kind| self.what.starts_with(kind))
    }

    /// The security event of linkwatch that can hold the value (`lw_security`).
    fn security_event(&self) -> String {
        let v = self.value;
        let detail = match self.what.split(' ').next() {
            Some("Wi-Fi") => format!("evil_twin (wlo1): unknown BSSID 02:00:5e:a1:b2:c3 (ch Some(6), None dBm) advertising our SSID {v:?}"),
            Some("host") => format!("dns_mismatch (wlo1): DNS 192.0.2.53 returned non-public IP 192.0.2.9 for {v}.example"),
            Some("point") => "gateway_change (wlo1): default gateway changed from 192.0.2.1 to 192.0.2.2".into(),
            _ => format!("gateway_change (wlo1): default gateway changed from {v} to {v}"),
        };
        format!("01-01 12:00:00 [high] {detail}")
    }
}

fn planted_session(id: &str, p: &Plant) -> SessionResult {
    let v = p.value;
    let at = DateTime::from_timestamp(1_800_003_600, 0).unwrap();
    let mut ep = mk_ep("wlo1", IfaceRole::Wifi, at, 90, PathState::LanDown, Verdict::WifiProblem, IncidentOrigin::Network, false);
    let line = format!("the log says {v} here");
    ep.context = vec![line.clone()];
    ep.context_msg = vec![crate::model::msg!("c_router_log", "router log: {prio} {line}", prio = "critical", line = line)];
    let point = if p.what.starts_with("point") { v } else { "Study" };
    let mut s = mk_session(
        id,
        &format!("{point} ({id})"),
        Some(point),
        8.0,
        vec![mk_iface("wlo1", IfaceRole::Wifi, 97.0, 1, None, None)],
        vec![ep],
    );
    let m = s.meta.as_mut().unwrap();
    m.label = Some(id.into());
    m.note = Some(format!("I moved {v}, then \"{v}\" ({v}) broke."));
    if p.what.starts_with("host") {
        m.host = v.into();
    }
    if p.what.starts_with("Wi-Fi") {
        let (iface, ssid) = ("wlo1".into(), Some(v.into()));
        m.targets = vec![PathTarget { iface, role: IfaceRole::Wifi, gateway_ip: None, gateway_mac: None, subnet: None, ssid }];
    }
    s.clock_synced = Some(false); // the comparison says it with the name of the session
    s.report.security_events = vec![p.security_event()];
    if !p.is_name() {
        let text = format!("The network changed at {v}.");
        s.report.findings_msg.push(Msg { code: "f_network_changed".into(), text, ..Default::default() });
    }
    s
}

fn mark(p: &Plant) -> MarkRow {
    let v = p.value;
    let place = if p.is_name() { "wlo1" } else { v };
    let msg = Msg { code: "mk_planted".into(), text: format!("This time is inside {place}."), ..Default::default() };
    MarkRow {
        id: "m-20260301T120000Z-0001".into(),
        at: "2026-03-01T12:00:00Z".parse().unwrap(),
        source: crate::model::MarkSource::Web,
        late: false,
        note: Some(format!("bad at {v}")),
        outcome: "no_fault".into(),
        incident: None,
        msg,
    }
}

/// The pack with the marks, over one session or a comparison of two on different networks.
fn pack(p: &Plant, two: bool, opts: &SupportOpts) -> SupportPack {
    let mut sessions = vec![planted_session("s-first", p)];
    if two {
        let mut other = planted_session("s-second", p);
        other.network = NetworkFingerprint { gateway_mac: Some("02:22:33:44:55:99".into()), ..Default::default() };
        sessions.push(other);
    }
    let log =
        parse_router_log(&format!("01/15/2027 09:00:00\tcritical\tT3 timeout {}\n", p.value), chrono::FixedOffset::east_opt(0).unwrap());
    assert_eq!(log.len(), 1);
    let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &log };
    let mut pack = build_pack(&input, opts);
    pack.put_marks(&[mark(p)], &sessions);
    pack
}

/// Each output of a pack: the four formats, and each string of the JSON as a person reads it.
fn outputs(pack: &SupportPack) -> Vec<(String, String)> {
    fn strings(at: &str, v: &serde_json::Value, out: &mut Vec<(String, String)>) {
        match v {
            serde_json::Value::String(s) => out.push((format!("json{at}"), s.clone())),
            serde_json::Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| strings(&format!("{at}[{i}]"), x, out)),
            serde_json::Value::Object(o) => o.iter().for_each(|(k, x)| strings(&format!("{at}.{k}"), x, out)),
            _ => {}
        }
    }
    let mut out = vec![
        ("text".into(), pack.short_text.clone()),
        ("md".into(), render_markdown(pack)),
        ("html".into(), render_html(pack)),
        ("json".into(), serde_json::to_string(pack).unwrap()),
    ];
    strings("", &serde_json::to_value(pack).unwrap(), &mut out);
    out
}

fn leaks(opts: impl Fn(Audience, SupportLang) -> SupportOpts) -> Vec<String> {
    let mut out = Vec::new();
    for (p, audience, lang, two) in PLANTS
        .iter()
        .flat_map(|p| READERS.map(|a| (p, a)))
        .flat_map(|(p, a)| LANGS.map(|l| (p, a, l)))
        .flat_map(|(p, a, l)| [false, true].map(|two| (p, a, l, two)))
    {
        for (field, text) in outputs(&pack(p, two, &opts(audience, lang))) {
            for part in p.parts.iter().filter(|part| text.contains(**part)) {
                out.push(format!("{} {audience:?} {lang:?} two={two} {field}: {part}", p.what));
            }
        }
    }
    out
}

/// H1. The default level of the two readers outside the home hides every kind of private value.
#[test]
fn a_pack_for_the_provider_or_the_landlord_hides_private_values_without_a_choice() {
    let found = leaks(|audience, lang| SupportOpts { audience, lang, ..Default::default() });
    assert!(found.is_empty(), "{} leaks:\n{}", found.len(), found.join("\n"));
}

/// The level that a person chose wins over the default of the audience, in both directions.
#[test]
fn a_chosen_level_wins_over_the_default_of_the_audience() {
    let strict = |lang| SupportOpts { audience: Audience::Admin, lang, redaction: Some(RedactionLevel::Strict), ..Default::default() };
    let found = leaks(|_, lang| strict(lang));
    assert!(found.is_empty(), "{} leaks:\n{}", found.len(), found.join("\n"));
    let host = PLANTS.iter().find(|p| p.what == "host name").unwrap();
    for audience in AUDIENCES {
        for level in [RedactionLevel::None, RedactionLevel::Standard, RedactionLevel::Strict] {
            let made = pack(host, true, &SupportOpts { audience, redaction: Some(level), ..Default::default() });
            assert_eq!(made.redaction, level, "{audience:?}");
            assert_eq!(made.free_text_notes.join(" ").contains("narwhal"), level != RedactionLevel::Strict, "{audience:?} {level:?}");
        }
    }
}

/// Without a choice: strict for the two readers outside the home, standard for `admin`.
#[test]
fn the_default_level_depends_on_the_audience() {
    let host = PLANTS.iter().find(|p| p.what == "host name").unwrap();
    for (audience, level) in
        [(Audience::Isp, RedactionLevel::Strict), (Audience::Landlord, RedactionLevel::Strict), (Audience::Admin, RedactionLevel::Standard)]
    {
        assert_eq!(pack(host, false, &SupportOpts { audience, ..Default::default() }).redaction, level, "{audience:?}");
    }
}

/// The names in a note: any letter case, a Ukrainian ending on a Latin name, the longer of two
/// names first. A text that linkwatch made keeps its words, also with a point named "router".
#[test]
fn strict_finds_a_name_as_a_person_writes_it_and_keeps_the_words_of_linkwatch() {
    let mut s = mk_session("s1", "router", Some("Router"), 8.0, vec![], vec![]);
    let m = s.meta.as_mut().unwrap();
    m.host = "narwhal".into();
    let target = |ssid: &str| PathTarget {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        gateway_ip: None,
        gateway_mac: None,
        subnet: None,
        ssid: Some(ssid.into()),
    };
    m.targets = ["Мережа Жирафа", "Zebra", "Zebra Fish", "7"].map(target).into();
    let strict = crate::redact::Redactor::new(RedactionLevel::Strict, std::slice::from_ref(&s));
    for (raw, want) in [
        ("мережа ЖИРАФА впала", "[hidden-ssid] впала"),
        ("ssid zebra fish, then Zebra", "ssid [hidden-ssid], then [hidden-ssid]"),
        ("Zebras stay, narwhalом is hidden", "Zebras stay, [host]ом is hidden"),
        ("7 drops near the Router", "7 drops near the [point]"),
    ] {
        assert_eq!(strict.free_text(raw), want, "{raw}");
    }
    assert_eq!(strict.text("The router did not answer."), "The router did not answer.");
}
