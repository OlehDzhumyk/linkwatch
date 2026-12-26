use super::*;
use crate::analyze::{BandStats, Episode, IfaceReport, LanReport, Report, RouterReport, is_load_provoked, parse_router_log};
use crate::incident_rows::fmt_stamp;
use crate::model::{IfaceRole, IncidentOrigin, Msg, NetworkFingerprint, PathState, SessionMeta, Verdict};
use crate::router::PortCheck;
use crate::router::types::CveItem;
use crate::router::{CveLookupResponse, RouterAudit};
use crate::session::SessionResult;
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

mod analyzed; // tasks 0200, 0525
mod ask_words;
mod busy_channel; // task 0636
mod coverage_limits;
mod default_level; // task 0763
mod evidence_pack;
mod golden_packs;
mod headline;
mod limits;
mod mac_iface; // task 0490
mod marks_pack; // task 0428
mod measured_time;
mod network_end;
mod no_data;
mod observer;
mod one_path_rows;
mod pack_text;
mod point_signal; // task 0373 f4
mod ticket_limits;
mod uk_plural;
mod wifi_only;

const AUDIENCES: [Audience; 3] = [Audience::Isp, Audience::Landlord, Audience::Admin];

fn base_fp() -> NetworkFingerprint {
    NetworkFingerprint {
        gateway_ip: Some(Ipv4Addr::new(192, 168, 0, 1)),
        gateway_mac: Some("aa:bb:cc:11:22:33".into()),
        subnet: Some("192.168.0.0/24".into()),
        bssids: vec!["aa:bb:cc:44:55:66".into()],
        isp_hop: Some(Ipv4Addr::new(198, 51, 100, 9)),
    }
}

fn mk_meta(id: &str, point: Option<&str>, label: Option<&str>, note: Option<&str>, sync: Option<bool>) -> SessionMeta {
    SessionMeta {
        v: 1,
        session: id.into(),
        started: DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        host: "probe-host-1".into(),
        version: "0.5.0".into(),
        point: point.map(String::from),
        label: label.map(String::from),
        note: note.map(String::from),
        config: serde_json::json!({}),
        host_id: None,
        tz_offset_s: Some(0),
        clock_synced: sync,
        network: Some(base_fp()),
        targets: Vec::new(),
        signals: None,
        adapters: Vec::new(),
    }
}

#[expect(clippy::too_many_arguments, reason = "a test builder: one argument per episode field")]
fn mk_ep(
    iface: &str,
    role: IfaceRole,
    start: DateTime<Utc>,
    secs: i64,
    state: PathState,
    cause: Verdict,
    origin: IncidentOrigin,
    speedtest: bool,
) -> Episode {
    Episode {
        iface: iface.into(),
        role,
        start,
        end: start + Duration::seconds(secs),
        duration_s: secs as f64,
        ticks: secs as u32,
        state,
        onset_state: state,
        cause,
        origin,
        band: (role == IfaceRole::Wifi).then(|| "5 GHz".into()),
        speedtest_active: speedtest,
        context: vec![],
        context_msg: vec![],
        finding: crate::analyze::attribution::Finding::network(),
        one_path: false,
        part_proven: false,
    }
}

/// A session; its episodes are sorted by start, as a report keeps them.
fn mk_session(
    id: &str,
    label: &str,
    point: Option<&str>,
    hours: f64,
    ifaces: Vec<IfaceReport>,
    mut episodes: Vec<Episode>,
) -> SessionResult {
    episodes.sort_by(|a, b| a.time_order(b));
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let t1 = t0 + Duration::milliseconds((hours * 3_600_000.0) as i64);
    let mut net_inc = 0u32;
    let mut load_inc = 0u32;
    let mut obs_inc = 0u32;
    let mut inc_inc = 0u32;
    let mut incidents = BTreeMap::new();
    let mut causes = BTreeMap::new();
    for ep in &episodes {
        if ep.origin == IncidentOrigin::Observer {
            obs_inc += 1;
        } else if is_load_provoked(ep) {
            load_inc += 1;
        } else if ep.is_inconclusive() {
            inc_inc += 1;
        } else {
            net_inc += 1;
            let k = ep.cause.as_str().to_string();
            *incidents.entry(k.clone()).or_default() += 1;
            *causes.entry(k).or_default() += 1;
        }
    }
    SessionResult {
        id: id.into(),
        label: label.into(),
        meta: Some(mk_meta(id, point, Some(label), None, Some(true))),
        network: base_fp(),
        clock_synced: Some(true),
        clock_jumps: 0,
        gaps: vec![],
        report: Report {
            from: Some(t0),
            to: Some(t1),
            hours,
            ifaces,
            episodes,
            causes,
            incidents,
            tick_s: 1.0,
            micro_max_s: 2.0,
            observer_incidents: obs_inc,
            network_incidents: net_inc,
            load_incidents: load_inc,
            inconclusive_incidents: inc_inc,
            ..Default::default()
        },
    }
}

fn mk_iface(iface: &str, role: IfaceRole, avail: f64, ep: u32, sig: Option<f64>, retries: Option<f64>) -> IfaceReport {
    IfaceReport {
        iface: iface.into(),
        role: Some(role),
        ticks: 28_800,
        had_link: true,
        availability_pct: avail,
        episodes: ep,
        gw_rtt_med: Some(if role == IfaceRole::Ethernet { 1.2 } else { 4.5 }),
        net_rtt_med: Some(12.4),
        signal_med: sig,
        retry_rate_per_min: retries,
        speed_med_mbps: Some(320.0),
        bands: if role == IfaceRole::Wifi {
            vec![BandStats { band: "5 GHz".into(), ticks: 28_800, availability_pct: avail, signal_med: sig, ..Default::default() }]
        } else {
            Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn s1_ideal_dual_path_isp_line_outage_and_docsis_match() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let ep_ts = t0 + Duration::hours(2);
    let mut sv = mk_session(
        "s1",
        "kitchen",
        Some("B1/F1/K"),
        8.0,
        vec![
            mk_iface("eth0", IfaceRole::Ethernet, 98.5, 1, None, None),
            mk_iface("wlo1", IfaceRole::Wifi, 98.5, 1, Some(-52.0), Some(12.0)),
        ],
        vec![mk_ep("eth0", IfaceRole::Ethernet, ep_ts, 30, PathState::IspDown, Verdict::LineProblem, IncidentOrigin::Network, false)],
    );
    sv.report.router = Some(RouterReport { samples: 500, uptime_resets: 0, wan_down_samples: 3, ..Default::default() });
    let tz = chrono::FixedOffset::east_opt(2 * 3600).unwrap();
    let docsis_line = format!("{} Critical SYNC Timing Synchronization failure", ep_ts.with_timezone(&tz).format("%m/%d/%Y %H:%M:%S"));
    let router_log = parse_router_log(&docsis_line, tz);

    let pack = build_pack(
        &SupportInput { sessions: &[sv], site: None, router_audit: None, cve: None, router_log: &router_log },
        &SupportOpts { audience: Audience::Isp, lang: SupportLang::En, ..Default::default() },
    );
    assert_eq!(pack.readiness.level, ReadinessLevel::High);
    assert!(!pack.readiness.do_not_file_isp_line_ticket);
    assert!(pack.ruled_out.wired_ethernet_tested);
    assert!(pack.ruled_out.router_zero_reboots);
    let ask = pack.asks.iter().find(|a| a.code == "isp_check_access_line").expect("the ISP ask");
    assert!(ask.summary.contains("access line"), "the hop was seen down: {ask:?}");
    assert_eq!(pack.incidents.len(), 1);
    assert!(pack.incidents[0].detail.contains("DOCSIS"));
    assert!(pack.short_text.contains("UTC"));
}

#[test]
fn an_upstream_outage_with_an_unseen_isp_hop_asks_the_isp_and_quotes_its_time() {
    // Both paths fail beyond the router and the ISP hop never answered (ADR 0009): the pack does
    // not call it a line fault, but it still sends the times to the ISP.
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let ep = mk_ep(
        "eth0",
        IfaceRole::Ethernet,
        t0 + Duration::hours(2),
        30,
        PathState::WanDown,
        Verdict::UpstreamProblem,
        IncidentOrigin::Network,
        false,
    );
    let ifaces = vec![
        mk_iface("eth0", IfaceRole::Ethernet, 98.5, 1, None, None),
        mk_iface("wlo1", IfaceRole::Wifi, 98.5, 1, Some(-52.0), Some(12.0)),
    ];
    let sv = mk_session("s1", "kitchen", None, 8.0, ifaces, vec![ep]);
    for (lang, line_words) in [(SupportLang::En, ["access line", "CMTS"]), (SupportLang::Uk, ["лінії доступу", "лічильників на вузлі"])]
    {
        let pack = build_pack(
            &SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] },
            &SupportOpts { audience: Audience::Isp, lang, ..Default::default() },
        );
        let ask = pack.asks.iter().find(|a| a.code == "isp_check_access_line").expect("the ISP ask");
        assert_eq!(ask.evidence_timestamps.len(), 1, "{ask:?}");
        assert_eq!(pack.incidents[0].cause, "upstream_problem");
        // Not proven a line fault: the ask does not send the ISP to the access line.
        for w in line_words {
            assert!(!ask.summary.contains(w) && !ask.rationale.contains(w), "{lang:?}: {ask:?}");
        }
    }
}

#[test]
fn the_access_line_ask_quotes_only_times_with_the_isp_hop_seen_down() {
    // One line episode (hop seen down), then 5 upstream episodes (hop unseen, ADR 0009). The ask
    // names the access line, so it quotes only the line time, not the 5 newer upstream times.
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let at = |h: i64, state: PathState, cause: Verdict| {
        mk_ep("eth0", IfaceRole::Ethernet, t0 + Duration::hours(h), 30, state, cause, IncidentOrigin::Network, false)
    };
    let mut eps = vec![at(1, PathState::IspDown, Verdict::LineProblem)];
    eps.extend((2..7).map(|h| at(h, PathState::WanDown, Verdict::UpstreamProblem)));
    let ifaces = || {
        vec![
            mk_iface("eth0", IfaceRole::Ethernet, 98.5, 6, None, None),
            mk_iface("wlo1", IfaceRole::Wifi, 98.5, 6, Some(-52.0), Some(12.0)),
        ]
    };
    let sv = mk_session("s1", "kitchen", None, 8.0, ifaces(), eps);
    let line_stamp = fmt_stamp(t0 + Duration::hours(1), sv.report.tz());
    for (lang, line_word, only_note) in
        [(SupportLang::En, "access line", "only the 1 outage(s)"), (SupportLang::Uk, "лінії доступу", "лише 1 збою")]
    {
        let opts = SupportOpts { audience: Audience::Isp, lang, ..Default::default() };
        let input = SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] };
        let pack = build_pack(&input, &opts);
        let ask = pack.asks.iter().find(|a| a.code == "isp_check_access_line").expect("the ISP ask");
        assert!(ask.summary.contains(line_word), "{lang:?}: {ask:?}");
        assert_eq!(ask.evidence_timestamps, std::slice::from_ref(&line_stamp), "{lang:?}");
        assert!(ask.rationale.contains(only_note), "{lang:?}: {ask:?}");
    }
    // The ISP hop answered in an `internet_problem` incident: no access-line ask.
    let eps = (1..4).map(|h| at(h, PathState::WanDown, Verdict::InternetProblem)).collect();
    let sv = mk_session("s2", "kitchen", None, 8.0, ifaces(), eps);
    let opts = SupportOpts { audience: Audience::Isp, lang: SupportLang::En, ..Default::default() };
    let pack = build_pack(&SupportInput { sessions: &[sv], site: None, router_audit: None, cve: None, router_log: &[] }, &opts);
    assert!(!pack.asks.iter().any(|a| a.code == "isp_check_access_line"), "{:?}", pack.asks);
}

#[test]
fn the_access_line_ask_lists_the_line_time_when_it_is_older_than_the_table_rows() {
    // One line episode on day 1, then 50 newer upstream episodes of the same length: the table keeps
    // the newest 50, so the line episode is not a row. The ask must still quote its time, or it would send
    // the ISP to the access line with no time to look at.
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let at = |start: DateTime<Utc>, state: PathState, cause: Verdict| {
        mk_ep("eth0", IfaceRole::Ethernet, start, 30, state, cause, IncidentOrigin::Network, false)
    };
    let mut eps = vec![at(t0 + Duration::days(1), PathState::IspDown, Verdict::LineProblem)];
    eps.extend((0..50).map(|h| at(t0 + Duration::days(2) + Duration::hours(h), PathState::WanDown, Verdict::UpstreamProblem)));
    let ifaces = vec![
        mk_iface("eth0", IfaceRole::Ethernet, 98.5, 51, None, None),
        mk_iface("wlo1", IfaceRole::Wifi, 98.5, 51, Some(-52.0), Some(12.0)),
    ];
    let sv = mk_session("s1", "kitchen", None, 80.0, ifaces, eps);
    let line_stamp = fmt_stamp(t0 + Duration::days(1), sv.report.tz());
    for (lang, line_word, only_note) in
        [(SupportLang::En, "access line", "only the 1 outage(s)"), (SupportLang::Uk, "лінії доступу", "лише 1 збою")]
    {
        let opts = SupportOpts { audience: Audience::Isp, lang, ..Default::default() };
        let input = SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] };
        let pack = build_pack(&input, &opts);
        assert_eq!(pack.incidents.len(), 50, "all of one duration: the table keeps the newest 50");
        let ask = pack.asks.iter().find(|a| a.code == "isp_check_access_line").expect("the ISP ask");
        assert!(ask.summary.contains(line_word), "{lang:?}: {ask:?}");
        assert_eq!(ask.evidence_timestamps, std::slice::from_ref(&line_stamp), "{lang:?}: {ask:?}");
        assert!(ask.rationale.contains(only_note), "{lang:?}: {ask:?}");
    }
}

#[test]
fn s2_wifi_only_negative_gating_and_landlord_poe_advice() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut sv_eth =
        mk_session("k", "kitchen", Some("B1/F1/K"), 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None)], vec![]);
    sv_eth.report.findings_msg.push(Msg {
        code: "f_lan".into(),
        text: "Active LAN devices: median 10, peak 15, distinct seen 20 (across 8 sweep(s)).".into(),
        args: BTreeMap::new(),
    });
    let sv_wifi = mk_session(
        "r2",
        "Bedroom 2",
        Some("B1/F1/R2"),
        8.0,
        vec![mk_iface("wlo1", IfaceRole::Wifi, 98.4, 3, Some(-73.0), Some(240.0))],
        vec![mk_ep(
            "wlo1",
            IfaceRole::Wifi,
            t0 + Duration::hours(1),
            8,
            PathState::LanDown,
            Verdict::WifiProblem,
            IncidentOrigin::Network,
            false,
        )],
    );

    let sessions = [sv_eth, sv_wifi];
    let isp_pack = build_pack(
        &SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Isp, ..Default::default() },
    );
    assert!(isp_pack.readiness.do_not_file_isp_line_ticket);
    assert_eq!(isp_pack.readiness.suggested_audience, Some(Audience::Landlord));
    assert!(!isp_pack.asks.iter().any(|a| a.code == "isp_check_access_line"));

    let landlord_pack = build_pack(
        &SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Landlord, ..Default::default() },
    );
    let poe = landlord_pack.asks.iter().find(|a| a.code == "landlord_wired_hallway_ap").expect("PoE ask present");
    assert!(poe.rationale.contains("PoE injector"));
    assert!(poe.rationale.contains("zero power socket"));
    assert!(landlord_pack.asks.iter().any(|a| a.code == "landlord_avoid_wireless_repeaters"));
}

#[test]
fn s3_speedtest_load_only_suppressed_from_unprovoked_isp_ticket() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut eth = mk_iface("eth0", IfaceRole::Ethernet, 99.9, 0, None, None);
    eth.loaded_net_rtt_med = Some(320.0);
    eth.net_rtt_med = Some(12.0);
    let sv = mk_session(
        "s3",
        "kitchen",
        None,
        8.0,
        vec![eth],
        vec![mk_ep(
            "eth0",
            IfaceRole::Ethernet,
            t0 + Duration::hours(1),
            6,
            PathState::WanDown,
            Verdict::LineProblem,
            IncidentOrigin::Network,
            true,
        )],
    );

    let pack = build_pack(
        &SupportInput { sessions: &[sv], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Isp, ..Default::default() },
    );
    assert!(pack.readiness.do_not_file_isp_line_ticket);
    assert!(pack.asks.iter().any(|a| a.code == "sqm_or_bridge_mode"));
    assert!(!pack.asks.iter().any(|a| a.code == "isp_check_access_line"));
}

#[test]
fn an_inconclusive_line_outage_is_listed_as_not_attributed_and_never_sent_to_the_isp() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut blind = mk_ep(
        "eth0",
        IfaceRole::Ethernet,
        t0 + Duration::hours(2),
        30,
        PathState::IspDown,
        Verdict::LineProblem,
        IncidentOrigin::Network,
        false,
    );
    blind.finding.attribution = crate::analyze::attribution::Attribution::Inconclusive;
    let sv = mk_session("s1b", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.0, 1, None, None)], vec![blind]);
    assert_eq!((sv.report.network_incidents, sv.report.inconclusive_incidents), (0, 1));

    let pack = build_pack(
        &SupportInput { sessions: &[sv], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Isp, lang: SupportLang::En, ..Default::default() },
    );
    assert!(!pack.asks.iter().any(|a| a.code == "isp_check_access_line"), "{:?}", pack.asks);
    assert_eq!(pack.incidents.len(), 1, "the row stays in the log");
    assert!(pack.incidents[0].inconclusive);
    let md = render::render_markdown(&pack);
    assert!(md.contains("not attributed (line_problem)"), "{md}");
}

#[test]
fn s4_router_reboots_and_s5_household_surge_and_s6_dns() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut sv = mk_session(
        "s4",
        "kitchen",
        None,
        8.0,
        vec![
            mk_iface("eth0", IfaceRole::Ethernet, 98.0, 2, None, None),
            mk_iface("wlo1", IfaceRole::Wifi, 98.0, 2, Some(-50.0), Some(10.0)),
        ],
        vec![
            mk_ep(
                "eth0",
                IfaceRole::Ethernet,
                t0 + Duration::minutes(30),
                15,
                PathState::LanDown,
                Verdict::RouterProblem,
                IncidentOrigin::Network,
                false,
            ),
            mk_ep(
                "eth0",
                IfaceRole::Ethernet,
                t0 + Duration::minutes(90),
                10,
                PathState::DnsDown,
                Verdict::Dns,
                IncidentOrigin::Network,
                false,
            ),
        ],
    );
    sv.report.router = Some(RouterReport { samples: 200, uptime_resets: 2, ..Default::default() });
    sv.report.findings_msg.push(Msg {
        code: "f_evening_rtt".into(),
        text: "eth0: evening internet RTT spikes".into(),
        args: BTreeMap::new(),
    });
    sv.report.findings_msg.push(Msg {
        code: "f_lan_evening".into(),
        text: "Evening client count increases (median 12 vs 5).".into(),
        args: BTreeMap::new(),
    });

    let pack = build_pack(
        &SupportInput { sessions: &[sv], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Admin, ..Default::default() },
    );
    assert!(pack.asks.iter().any(|a| a.code == "replace_or_inspect_router"));
    assert!(pack.asks.iter().any(|a| a.code == "dns_resolver_check"));
    assert!(!pack.asks.iter().any(|a| a.code == "isp_evening_congestion"));
    assert!(pack.findings.iter().any(|f| f.contains("household device count")));
}

#[test]
fn s7_security_rogue_dhcp_cve_and_passive_scope() {
    let mut sv = mk_session("s7", "kitchen", None, 4.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None)], vec![]);
    sv.report.security_events.push("12:00:00 [high] rogue_gateway (eth0): DHCP server changed from 192.0.2.1 to 192.0.2.99".into());
    // The analyzer sets the change time from this event (stage `context`); the pack reads it.
    sv.report.last_dhcp_server_change = chrono::DateTime::from_timestamp(1_800_000_000, 0);

    let no_audit = build_pack(
        &SupportInput { sessions: &[sv.clone()], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Isp, ..Default::default() },
    );
    assert!(no_audit.readiness.do_not_file_isp_line_ticket);
    assert!(no_audit.asks.iter().any(|a| a.code == "local_rogue_dhcp"));

    let admin_no_audit = build_pack(
        &SupportInput { sessions: &[sv.clone()], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Admin, ..Default::default() },
    );
    assert!(admin_no_audit.security_notes.iter().any(|s| s.contains("passive")));

    let audit = RouterAudit {
        adapter_used: "upnp".into(),
        ports: vec![PortCheck { port: 23, service: "telnet".into(), open: true, risk: "high".into() }],
        ..Default::default()
    };
    let cve = CveLookupResponse {
        queried_at: Utc::now(),
        cached: false,
        source: "nvd".into(),
        query: "Router".into(),
        total: 1,
        kev_count: 1,
        items: vec![CveItem {
            id: "CVE-2025-0001".into(),
            severity: "CRITICAL".into(),
            cvss: Some(9.8),
            kev: true,
            summary: "rce".into(),
            published: None,
            url: "".into(),
        }],
        note: None,
    };
    let with_audit = build_pack(
        &SupportInput { sessions: &[sv], site: None, router_audit: Some(&audit), cve: Some(&cve), router_log: &[] },
        &SupportOpts { audience: Audience::Admin, ..Default::default() },
    );
    assert!(with_audit.asks.iter().any(|a| a.code == "admin_firmware_hardening"));
}

/// The two sessions of the S8-S12 test: an early short run with private text, markup and a
/// line outage every 40 s, and a later healthy run of 7 h. `t0` is the start of the early run.
fn redaction_sessions(t0: DateTime<Utc>) -> (SessionResult, SessionResult) {
    let mut eps = Vec::new();
    for i in 0..100 {
        eps.push(mk_ep(
            "eth0",
            IfaceRole::Ethernet,
            t0 + Duration::seconds(i * 40),
            5,
            PathState::IspDown,
            Verdict::LineProblem,
            IncidentOrigin::Network,
            false,
        ));
    }
    let mut s_early = mk_session(
        "early",
        "Living Room | Flat",
        Some("B1/F1/R1"),
        1.2, // S8 short run -> Low
        vec![mk_iface("eth0", IfaceRole::Ethernet, 95.0, 100, Some(-78.0), Some(150.0))],
        eps,
    );
    s_early.label = "Living Room | <script>alert(1)</script>".into();
    s_early.meta = Some(mk_meta(
        "early",
        Some("B1/F1/R1"),
        Some("Living Room | <script>alert(1)</script>"),
        Some("token=secret123 path /home/alice/secret on 192.168.42.10 MAC aa:bb:cc:dd:ee:ff SSID \"MyPrivateWifi\""),
        Some(false),
    ));
    s_early.clock_synced = Some(false);
    s_early.report.observer_findings_msg.push(Msg {
        code: "o_power_save".into(),
        text: "Wi-Fi power-save was ON".into(),
        args: BTreeMap::new(),
    });
    s_early.report.findings_msg.push(Msg {
        code: "f_lan".into(),
        text: "Active LAN devices: median 9, peak 14".into(),
        args: BTreeMap::new(),
    });
    s_early.report.lan = Some(LanReport { samples: 10, arp_alive_med: Some(9.0), arp_alive_max: Some(14), ..Default::default() });

    let mut s_late = mk_session(
        "late",
        "Living Room",
        Some("B1/F1/R1"),
        7.0,
        vec![mk_iface("eth0", IfaceRole::Ethernet, 99.9, 0, Some(-52.0), Some(12.0))],
        vec![],
    );
    s_late.report.from = Some(t0 + Duration::hours(24));
    s_late.report.to = Some(t0 + Duration::hours(31));
    (s_early, s_late)
}

#[test]
fn s8_s9_s10_s11_s12_redaction_length_escaping_and_i18n() {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let (s_early, s_late) = redaction_sessions(t0);

    // Standard: masks MAC/paths, omits LAN occupancy, keeps point name; Low readiness (S8/S11).
    let std_uk = build_pack(
        &SupportInput { sessions: &[s_early.clone(), s_late.clone()], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Isp, lang: SupportLang::Uk, redaction: Some(RedactionLevel::Standard), ..Default::default() },
    );
    assert_eq!(std_uk.readiness.level, ReadinessLevel::Low);
    assert!(std_uk.short_text.chars().count() <= 2000, "len={}", std_uk.short_text.chars().count());
    assert!(std_uk.title.contains("провайдера"));
    assert!(std_uk.findings.iter().any(|f| f.contains("До / Після")));
    assert!(!std_uk.findings.iter().any(|f| f.contains("LAN devices")), "{:#?}", std_uk.findings);
    let md_uk = render_markdown(&std_uk);
    assert!(md_uk.contains("Living Room \\|"));
    assert!(!md_uk.contains("aa:bb:cc:dd:ee:ff"));
    assert!(md_uk.contains("aa:bb:cc:xx:xx:xx"));
    assert!(!md_uk.contains("/home/alice"));
    assert!(!md_uk.contains("token=secret123"));
    let html_uk = render_html(&std_uk);
    assert!(!html_uk.contains("<script>alert(1)</script>"));
    assert!(html_uk.contains("&lt;script&gt;"));
    assert!(!html_uk.contains("<script"));
    assert!(!html_uk.contains("http://") && !html_uk.contains("https://"));

    // Strict: strips IPs, SSIDs, hostnames, generalizes point labels.
    let strict_en = build_pack(
        &SupportInput { sessions: &[s_early], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Admin, lang: SupportLang::En, redaction: Some(RedactionLevel::Strict), ..Default::default() },
    );
    assert_eq!(strict_en.points[0].label, "Point A");
    let joined_notes = strict_en.free_text_notes.join(" ");
    assert!(!joined_notes.contains("192.168.42.10"), "{joined_notes}");
    assert!(joined_notes.contains("192.0.2."));
    assert!(!joined_notes.contains("MyPrivateWifi"), "{joined_notes}");
    assert!(!joined_notes.contains("/home/alice"), "{joined_notes}");
}

#[test]
fn s11_different_networks_downgrade_readiness() {
    let s1 = mk_session("n1", "Flat 1", Some("B1/F1/R1"), 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.0, 1, None, None)], vec![]);
    let mut s2 =
        mk_session("n2", "Flat 2", Some("B1/F2/R1"), 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 99.0, 1, None, None)], vec![]);
    let diff_fp =
        NetworkFingerprint { gateway_mac: Some("02:22:33:44:55:99".into()), subnet: Some("10.20.0.0/24".into()), ..Default::default() };
    s2.network = diff_fp;

    let pack = build_pack(
        &SupportInput { sessions: &[s1, s2], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Isp, ..Default::default() },
    );
    assert_eq!(pack.readiness.level, ReadinessLevel::Low);
    assert!(pack.readiness.warning_codes.contains(&"warn_network_mismatch".to_string()));
}

#[test]
fn polluted_observer_lowers_readiness() {
    let mut s = mk_session(
        "late-ticks",
        "Hall",
        Some("B1/F1/R1"),
        8.0,
        vec![
            mk_iface("eth0", IfaceRole::Ethernet, 99.9, 0, None, None),
            mk_iface("wlo1", IfaceRole::Wifi, 99.9, 0, Some(-55.0), Some(5.0)),
        ],
        vec![],
    );
    s.clock_synced = Some(true);
    s.meta = Some(mk_meta("late-ticks", Some("B1/F1/R1"), Some("Hall"), None, Some(true)));
    let opts = SupportOpts { audience: Audience::Admin, lang: SupportLang::En, ..Default::default() };
    let clean =
        build_pack(&SupportInput { sessions: std::slice::from_ref(&s), site: None, router_audit: None, cve: None, router_log: &[] }, &opts);
    assert!(!clean.readiness.warning_codes.iter().any(|c| c == "warn_observer_polluted"));
    s.report.observer_trust = crate::analyze::ObserverTrust {
        level: crate::analyze::TrustLevel::Polluted,
        reasons: vec![Msg { code: "t_overrun".into(), text: "2.0% of probe ticks were late".into(), args: BTreeMap::new() }],
    };
    let p =
        build_pack(&SupportInput { sessions: std::slice::from_ref(&s), site: None, router_audit: None, cve: None, router_log: &[] }, &opts);
    assert_eq!(p.readiness.level, ReadinessLevel::Low, "{:?}", p.readiness);
    assert!(p.readiness.warning_codes.iter().any(|c| c == "warn_observer_polluted"));
    // Task 0376: no redirect, but the pack for the provider says that the person chooses first.
    let isp = SupportOpts { audience: Audience::Isp, ..opts.clone() };
    let r =
        build_pack(&SupportInput { sessions: std::slice::from_ref(&s), site: None, router_audit: None, cve: None, router_log: &[] }, &isp)
            .readiness;
    assert!(!r.do_not_file_isp_line_ticket && r.choose_recipient, "{r:?}");
}

#[test]
fn incident_local_time_uses_the_utc_offset_of_the_session_not_of_the_host() {
    // 2027-01-15 08:00:00 UTC; the session was recorded at +05:30.
    let ep_ts = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut sv = mk_session(
        "tz",
        "hall",
        Some("B1/F1/H"),
        8.0,
        vec![mk_iface("eth0", IfaceRole::Ethernet, 98.5, 1, None, None)],
        vec![mk_ep("eth0", IfaceRole::Ethernet, ep_ts, 30, PathState::IspDown, Verdict::LineProblem, IncidentOrigin::Network, false)],
    );
    sv.report.tz_offset_s = 19_800;
    let pack = build_pack(
        &SupportInput { sessions: &[sv], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Isp, ..Default::default() },
    );
    let want = ep_ts.with_timezone(&chrono::FixedOffset::east_opt(19_800).unwrap()).format("%H:%M:%S +05:30").to_string();
    assert_eq!(pack.incidents[0].start_local, want);
    let ask = pack.asks.iter().find(|a| a.code == "isp_check_access_line").expect("line ask");
    assert!(ask.evidence_timestamps[0].ends_with(&want), "{:?}", ask.evidence_timestamps);
}

#[test]
fn session_time_shows_the_date_when_it_is_another_day_than_utc() {
    // 2027-01-15 08:00:00 UTC is 2027-01-14 22:00:00 at -10:00.
    let ep_ts = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let net = mk_ep("eth0", IfaceRole::Ethernet, ep_ts, 30, PathState::IspDown, Verdict::LineProblem, IncidentOrigin::Network, false);
    // A short outage during a speed test is load-provoked: it goes to the bufferbloat ask.
    let load_ts = ep_ts + Duration::hours(1);
    let load = mk_ep("eth0", IfaceRole::Ethernet, load_ts, 20, PathState::WanDown, Verdict::LineProblem, IncidentOrigin::Network, true);
    let mut sv = mk_session("tz", "hall", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 98.5, 1, None, None)], vec![net, load]);
    sv.report.tz_offset_s = -36_000;
    sv.report.load_incidents = 1;
    let pack = build_pack(
        &SupportInput { sessions: &[sv], site: None, router_audit: None, cve: None, router_log: &[] },
        &SupportOpts { audience: Audience::Isp, ..Default::default() },
    );
    assert_eq!(pack.incidents[0].start_local, "2027-01-14 22:00:00 -10:00");
    let sqm = pack.asks.iter().find(|a| a.code == "sqm_or_bridge_mode").expect("bufferbloat ask");
    assert_eq!(sqm.evidence_timestamps, vec!["2027-01-15 09:00:00 UTC / 2027-01-14 23:00:00 -10:00".to_string()], "session time too");
}

#[test]
fn a_cut_incident_table_says_so_and_keeps_the_longest_outages() {
    // 60 episodes: the 5 outages of 4 s are the oldest, 55 micro-drops of 1 s come after them.
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let eps = (0..60)
        .map(|i| {
            let (start, secs) = (t0 + Duration::minutes(i), if i < 5 { 4 } else { 1 });
            mk_ep("eth0", IfaceRole::Ethernet, start, secs, PathState::IspDown, Verdict::LineProblem, IncidentOrigin::Network, false)
        })
        .collect();
    let sv = mk_session("s1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 98.5, 60, None, None)], eps);
    let input = SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] };
    for (lang, table_note, text_note, long_row) in [
        (SupportLang::En, "50 of 60 incidents shown", "5 of 60 incidents shown", "eth0 4s"),
        (SupportLang::Uk, "Показано збоїв: 50 з 60", "Показано збоїв: 5 з 60", "eth0 4 с"),
    ] {
        let pack = build_pack(&input, &SupportOpts { lang, ..Default::default() });
        assert_eq!(pack.incidents.iter().filter(|r| r.duration_s > 3.0).count(), 5, "{lang:?}: the long outages stay");
        assert!(pack.incidents.windows(2).all(|w| w[0].start_utc > w[1].start_utc), "{lang:?}: newest first");
        for page in [render_markdown(&pack), render_html(&pack)] {
            assert!(page.contains(table_note), "{lang:?}: {page}");
        }
        assert!(pack.short_text.contains(text_note), "{lang:?}: {}", pack.short_text);
        assert_eq!(pack.short_text.matches(long_row).count(), 5, "{lang:?}: {}", pack.short_text);
        assert_eq!(serde_json::to_value(&pack).unwrap()["incidents_total"], 60, "{lang:?}");
    }
}

#[test]
fn an_ask_quotes_a_drop_that_the_table_leaves_out() {
    // 50 long outages fill the table. The drop is 1 s, so it is not a row: the newest or the oldest of 51 (task 0170).
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let cases = [(Verdict::Dns, "dns_resolver_check"), (Verdict::RouterProblem, "replace_or_inspect_router")];
    for ((cause, code), drop_m) in cases.into_iter().flat_map(|c| [(c, 60), (c, -10)]) {
        let ep = |m: i64, secs: i64, cause: Verdict| {
            let start = t0 + Duration::minutes(m);
            mk_ep("eth0", IfaceRole::Ethernet, start, secs, PathState::WanDown, cause, IncidentOrigin::Network, false)
        };
        let mut eps: Vec<Episode> = (0..50).map(|m| ep(m, 30, Verdict::UpstreamProblem)).collect();
        eps.push(ep(drop_m, 1, cause));
        let sv = mk_session("s1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 98.5, 51, None, None)], eps);
        let input = SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] };
        let pack = build_pack(&input, &SupportOpts::default());
        let ask = pack.asks.iter().find(|a| a.code == code).expect("the ask");
        assert_eq!(ask.evidence_timestamps, [fmt_stamp(t0 + Duration::minutes(drop_m), sv.report.tz())], "{ask:?}");
    }
}

/// Task 0326 round 2b (ADR 0013 D4 rule 3): the start of the kept data reaches the pack, in
/// English and in Ukrainian (the text of `locale_uk.ts`). Synthetic data only.
#[test]
fn the_pack_names_the_start_of_the_kept_data_in_both_languages() {
    let mut sv = mk_session("k1", "kitchen", None, 8.0, vec![mk_iface("eth0", IfaceRole::Ethernet, 100.0, 0, None, None)], vec![]);
    let from = "2026-03-02 00:00 UTC";
    let m = crate::model::msg!("f_data_kept_from", "The data of this report starts at {from} (rule: {rule}).", from = from, rule = "age");
    sv.report.findings_msg.push(m);
    // (language, words of the sentence)
    for (lang, words) in [(SupportLang::En, "The data of this report starts at"), (SupportLang::Uk, "Дані цього звіту починаються")]
    {
        let input = SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] };
        let p = build_pack(&input, &SupportOpts { audience: Audience::Admin, lang, ..Default::default() });
        let md = render_markdown(&p);
        assert!(md.contains(words) && md.contains(from), "{lang:?}: {md}");
    }
    // Review r1 f6: the kept start is no monitor gap; a real gap line still is. (row, gap lines, warned)
    sv.report.kept_from = Some(DateTime::from_timestamp(1_800_000_000, 0).unwrap());
    for (row, lines, warned) in [("only the kept start", 1, false), ("the kept start and one gap", 2, true)] {
        sv.report.monitor_gaps = (0..lines).map(|i| format!("gap line {i}")).collect();
        let input = SupportInput { sessions: std::slice::from_ref(&sv), site: None, router_audit: None, cve: None, router_log: &[] };
        let p = build_pack(&input, &SupportOpts { audience: Audience::Isp, ..Default::default() });
        assert_eq!(p.readiness.warning_codes.iter().any(|c| c == "warn_monitor_gaps"), warned, "{row}");
    }
}
