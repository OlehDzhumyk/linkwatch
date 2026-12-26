//! What a person reads in the pack: the session limits (task 0207) and, for `--lang uk`, no
//! English left over (task 0196). Synthetic data only.

use super::*;
use crate::analyze::SessionBlind;
use crate::analyze::attribution::{BlindCause, Element};

/// One cable path: an outage beyond the router and a micro-drop, the ISP hop never seen, with
/// the messages that the analyzer writes for such a session.
fn one_path_session() -> SessionResult {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let ep = |m: i64, secs: i64, state: PathState, cause: Verdict| {
        mk_ep("eth0", IfaceRole::Ethernet, t0 + Duration::minutes(m), secs, state, cause, IncidentOrigin::Network, false)
    };
    let mut outage = ep(30, 90, PathState::WanDown, Verdict::UpstreamProblem);
    outage.context_msg = vec![lw_model::msg!("c_signal", "signal dropped to {min} dBm (usual {base})", min = -80, base = -55)];
    let eps = vec![outage, ep(60, 1, PathState::LanDown, Verdict::SinglePath)];
    let mut sv = mk_session("u1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 98.9, 1, None, None)], eps);
    sv.report.findings_msg = vec![
        lw_model::msg!("f_never_link", "{iface}: never had link during this session (not connected)", iface = "wlo1"),
        lw_model::msg!(
            "f_iface",
            "{iface} ({role}): available {avail}%, {ep} outages, {micro} micro-drops, longest {longest}s, router RTT {gw} ms, internet RTT {net} ms",
            iface = "eth0",
            role = "ethernet",
            avail = "98.900",
            ep = 1,
            micro = 1,
            longest = "90",
            gw = "1.2",
            net = "12.4"
        ),
        lw_model::msg!("f_stalls", "{iface}: {n} stalls (path answered, but very late)", iface = "eth0", n = 3),
        lw_model::msg!("f_wan_pps", "Router WAN packet rate (clamped): p95 {rx} pkt/s down, {tx} pkt/s up.", rx = 10, tx = 5),
    ];
    let mut observer = lw_model::msg!("o_cpu", "Observer CPU peaked at {v}%.", v = 97);
    observer.text = format!("Observer: {}", observer.text);
    sv.report.findings_msg.push(observer);
    sv.report.session_blinds = vec![SessionBlind {
        element: Element::Line,
        by: BlindCause::IspHopUnknown,
        share_pct: 100.0,
        msg: lw_model::msg!("sb_isp_hop_unknown", "The ISP hop was not known during {n} outage(s) beyond the router.", n = 2),
    }];
    sv
}

fn pack_for(sv: &SessionResult, audience: Audience, lang: SupportLang) -> SupportPack {
    let input = SupportInput { sessions: std::slice::from_ref(sv), site: None, router_audit: None, cve: None, router_log: &[] };
    build_pack(&input, &SupportOpts { audience, lang, ..Default::default() })
}

fn formats(p: &SupportPack) -> [(&'static str, String); 4] {
    [("text", p.short_text.clone()), ("md", render_markdown(p)), ("html", render_html(p)), ("json", serde_json::to_string(p).unwrap())]
}

#[test]
fn every_format_and_audience_says_the_isp_hop_was_not_known() {
    let sv = one_path_session();
    for (lang, needle) in [
        (SupportLang::En, "ISP hop was not known during 2 outage(s)"),
        (SupportLang::Uk, "Під час обривів за роутером (кількість: 2) перший вузол провайдера був невідомий"),
    ] {
        for audience in AUDIENCES {
            for (format, out) in formats(&pack_for(&sv, audience, lang)) {
                assert!(out.contains(needle), "{lang:?} {audience:?} {format}:\n{out}");
            }
        }
    }
}

/// Words of the English strings that task 0196 found in the Ukrainian pack.
const ENGLISH: &[&str] = &[
    "never had link",
    "available",
    "stalls",
    "packet rate",
    "Observer",
    "network incidents",
    "signal dropped",
    "usual",
    "Point",
    "Path",
    "Hours",
    "Avail",
    "Outages",
    "Router RTT",
    "Net RTT",
    "Start (UTC)",
    "Local time",
    "Dur (s)",
    "State",
    "Cause",
    "Detail",
    "Note",
    "Timestamps",
    "Status",
    "RF path",
    "wan_down",
    "lan_down",
    "single_path",
    "upstream_problem",
    "ethernet",
    "ISP hop",
];

/// The body of a rendered pack: the HTML without its head and tags.
fn body(format: &str, out: &str) -> String {
    if format != "html" {
        return out.to_string();
    }
    let mut text = String::new();
    let mut in_tag = false;
    for c in out.split("</head>").nth(1).unwrap_or(out).chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                text.push(' ');
            }
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    text
}

#[test]
fn the_ukrainian_pack_has_no_english_findings_headers_labels_or_state_codes() {
    let mut sv = one_path_session();
    sv.report.hours = 1.0; // a short run, so the pack has a warning with its note label
    for audience in AUDIENCES {
        let pack = pack_for(&sv, audience, SupportLang::Uk);
        // JSON keeps field names and the codes `state` and `cause`: they are data, not text.
        for (format, out) in formats(&pack).into_iter().filter(|f| f.0 != "json") {
            let text = body(format, &out);
            for word in ENGLISH {
                assert!(!text.contains(word), "{audience:?} {format}: English {word:?}\n{text}");
            }
        }
        let json = serde_json::to_string(&(&pack.findings, &pack.session_limits, &pack.points[0].label)).unwrap();
        assert!(!json.contains("available") && !json.contains("Observer"), "{json}");
        assert!(pack.incidents.iter().all(|i| !i.detail.contains("signal dropped")), "{:?}", pack.incidents);
    }
    let md = render_markdown(&pack_for(&sv, Audience::Isp, SupportLang::Uk));
    for uk in ["Інтернет недоступний", "Збій за роутером", "Один шлях", "Спостерігач:", "сигнал упав до -80 dBm", "(Кабель)"]
    {
        assert!(md.contains(uk), "missing {uk:?}\n{md}");
    }
}

#[test]
fn a_strict_ukrainian_pack_names_the_point_in_ukrainian() {
    let input_sv = one_path_session();
    let input = SupportInput { sessions: std::slice::from_ref(&input_sv), site: None, router_audit: None, cve: None, router_log: &[] };
    let opts = SupportOpts { lang: SupportLang::Uk, redaction: Some(RedactionLevel::Strict), ..Default::default() };
    assert_eq!(build_pack(&input, &opts).points[0].label, "Точка A");
}

/// Two sessions: the network match reason is an argument of another message.
#[test]
fn a_ukrainian_comparison_translates_the_reason_inside_the_finding() {
    let a = one_path_session();
    let mut b = one_path_session();
    b.id = "u2".into();
    let input = SupportInput { sessions: &[a, b], site: None, router_audit: None, cve: None, router_log: &[] };
    let pack = build_pack(&input, &SupportOpts { lang: SupportLang::Uk, redaction: Some(RedactionLevel::Standard), ..Default::default() });
    let all = pack.findings.join("\n");
    assert!(all.contains("той самий MAC шлюзу"), "{all}");
    assert!(!all.contains("same gateway"), "{all}");
    // Each session has the ISP hop limit and, with its one path, the one-path limit (task 0313).
    let limits = &pack.session_limits;
    for needle in ["перший вузол провайдера був невідомий", "Вимірювали лише один шлях"]
    {
        let named = limits.iter().filter(|l| l.starts_with("kitchen: ") && l.contains(needle)).count();
        assert_eq!(named, 2, "{needle:?} once per session, with its point: {limits:?}");
    }
    assert_eq!(limits.len(), 4, "{limits:?}");
}

/// Long inconclusive outages, then short network outages (newer): (long, durations of the short).
const ISP_TICKET_ROWS: &[(i64, &[i64])] = &[
    (5, &[7, 8]),  // longer unattributed rows fill the ticket text (task 0211)
    (50, &[7, 7]), // longer unattributed rows fill the whole incident table (task 0251)
];

#[test]
fn the_isp_pack_keeps_network_caused_rows_before_longer_unattributed_ones() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let ep = |m: i64, secs: i64, cause: Verdict| {
        let start = t0 + Duration::minutes(m * 10);
        mk_ep("eth0", IfaceRole::Ethernet, start, secs, PathState::IspDown, cause, IncidentOrigin::Network, false)
    };
    for &(long, short) in ISP_TICKET_ROWS {
        let mut eps: Vec<Episode> = (0..long).map(|m| ep(m, 120, Verdict::LineProblem)).collect();
        for e in &mut eps {
            e.finding.attribution = crate::analyze::attribution::Attribution::Inconclusive;
        }
        eps.extend((long..).zip(short).map(|(m, &secs)| ep(m, secs, Verdict::LineProblem)));
        let total = eps.len();
        let sv = mk_session("n1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 98.0, 7, None, None)], eps);
        let pack = pack_for(&sv, Audience::Isp, SupportLang::En);

        let text = &pack.short_text;
        for secs in short {
            let row = format!("eth0 {secs}s [line_problem]");
            let same = short.iter().filter(|s| *s == secs).count();
            assert_eq!(text.matches(&row).count(), same, "{long} long, {row}:\n{text}");
        }
        let note = format!("5 of {total} incidents shown: network-caused first, then the longest");
        assert!(text.contains(&note), "{long} long:\n{text}");

        // The attachments hold the same rows and say how they were chosen.
        assert_eq!(pack.incidents.iter().filter(|r| !r.inconclusive).count(), short.len(), "{long} long");
        let shown = pack.incidents.len();
        let table_note = if shown < total {
            format!("{shown} of {total} incidents shown: network-caused first, then the longest")
        } else {
            format!("{shown} of {total} incidents shown, newest first.")
        };
        for (format, out) in [("md", render_markdown(&pack)), ("html", render_html(&pack))] {
            assert!(out.contains(&table_note), "{long} long, {format}: {table_note:?}\n{out}");
        }
    }
}
