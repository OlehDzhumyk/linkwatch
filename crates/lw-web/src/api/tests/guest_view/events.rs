//! The guest copy of the events.

use super::*;

/// Each row: the line, and the texts a guest must not see.
fn hidden_rows() -> Vec<(&'static str, EventKind, Vec<String>)> {
    let mut rows = vec![
        ("a lease with no DNS", lease(public(SERVER), vec![], None), vec![addr(SERVER)]),
        ("a lease whose DNS is the gateway", lease(role(HostRole::Gateway), vec![role(HostRole::Gateway)], None), vec![]),
        (
            "a public resolver of the lease",
            lease(role(HostRole::Gateway), vec![role(HostRole::Gateway), public(RESOLVER)], None),
            vec![addr(RESOLVER)],
        ),
        ("a new server: the server before", lease(role(HostRole::Lan), vec![], Some(public(SERVER))), vec![addr(SERVER)]),
        (
            "IPv6 of a link change",
            EventKind::LinkChange { iface: "wlo1".into(), from: LinkState::default(), to: with_v6() },
            vec![V6.into(), GW6.into()],
        ),
        (
            "IPv4 and the gateway of a link change (task 0540 f1)",
            EventKind::LinkChange { iface: "wlo1".into(), from: LinkState::default(), to: with_v4() },
            vec![addr(HOST4), addr(GW)],
        ),
        ("the target of a trace (task 0540 f10)", trace_to(TRACED), vec![addr(TRACED)]),
        (
            "the ISP hop of the network",
            EventKind::NetworkInfo { fingerprint: NetworkFingerprint { isp_hop: Some(ISP_HOP.into()), ..Default::default() } },
            vec![addr(ISP_HOP)],
        ),
        // Task 0486 r3 (f2, owner decision "strip now"): the BSSIDs and the gateway of an event.
        (
            "the gateway and the BSSIDs of the network",
            EventKind::NetworkInfo { fingerprint: network_ids() },
            vec![addr(GW), GW_MAC.into(), BSSID_A.into()],
        ),
        // Task 0486 r3 f1: free text that names the ISP hop, the gateway or its MACs.
        (
            "the ISP hop of a note",
            EventKind::Note { text: format!("isp hop {} (was None)", addr(ISP_HOP)) },
            vec![addr(ISP_HOP), "isp hop".into()],
        ),
        (
            "the gateway and its MACs of a security event",
            EventKind::Security {
                detector: "gateway_mac_change".into(),
                severity: "high".into(),
                iface: Some("wlo1".into()),
                detail: format!("gateway {} MAC changed from {GW_MAC} to {BSSID_A}", addr(GW)),
            },
            vec![addr(GW), GW_MAC.into(), BSSID_A.into()],
        ),
        // Task 0491: free text of the kernel and of an error keeps its words, not its addresses.
        (
            "the MAC of a host alert",
            EventKind::HostAlert {
                alert: crate::model::HostAlertKind::DriverReset,
                detail: format!("wlo1: reset by {GW_MAC}"),
                iface: Some("wlo1".into()),
                cause: None,
            },
            vec![GW_MAC.into()],
        ),
        (
            "the address of a task error",
            EventKind::TaskRestart { task: "wlo1 probe".into(), error: format!("connect {}:53 refused", addr(GW)) },
            vec![addr(GW)],
        ),
        // Task 0751 (review 0750 f3): the hash names one public address, so a guest could compare two.
        ("the hash of the public address", public_addr("0123456789abcdef"), vec!["0123456789abcdef".into()]),
    ];
    rows.extend(wifi_rows());
    rows
}

/// The BSSIDs of Wi-Fi events (task 0486 r3 f2), rows of [`hidden_rows`].
fn wifi_rows() -> Vec<(&'static str, EventKind, Vec<String>)> {
    vec![
        (
            "the BSSIDs of a roam",
            EventKind::Roam { iface: "wlo1".into(), from_bssid: Some(BSSID_A.into()), to_bssid: Some(BSSID_B.into()), not_before: None },
            vec![BSSID_A.into(), BSSID_B.into()],
        ),
        (
            "the BSSID of a reconnect",
            EventKind::Reconnect { iface: "wlo1".into(), bssid: Some(BSSID_A.into()), not_before: None },
            vec![BSSID_A.into()],
        ),
        (
            "the BSSID of a Wi-Fi disconnect",
            EventKind::WifiDisconnect {
                iface: "wlo1".into(),
                bssid: Some(BSSID_B.into()),
                reason_code: Some(3),
                reason: None,
                by_ap: Some(true),
                timed_out: false,
            },
            vec![BSSID_B.into()],
        ),
    ]
}

/// The owner gets every line as stored; a guest gets none of the texts of its row.
#[test]
fn a_guest_gets_no_address_of_a_lease_a_link_or_the_isp_hop() {
    for (case, kind, hidden) in hidden_rows() {
        let e = env(kind);
        assert_eq!(*for_role(&e, &Reader::Owner), e, "{case}: the owner gets the line as stored");
        let owner = json(&e);
        let seen = for_role(&e, &guest());
        let text = json(&seen);
        for h in &hidden {
            assert!(owner.contains(h.as_str()), "{case}: the owner gets {h}: {owner}");
            assert!(!text.contains(h.as_str()), "{case}: a guest got {h}: {text}");
        }
        assert!(
            text.contains("wlo1") || matches!(seen.rec, Record::Event(EventKind::NetworkInfo { .. } | EventKind::Note { .. })),
            "{case}: the rest stays: {text}"
        );
        if hidden.is_empty() {
            assert_eq!(*seen, e, "{case}: nothing to hide, the line as stored");
        }
    }
}

/// The roles of a lease stay for a guest; only the addresses go.
#[test]
fn a_guest_keeps_the_roles_of_a_lease() {
    let e = env(lease(public(SERVER), vec![role(HostRole::Gateway), public(RESOLVER)], Some(public(RESOLVER))));
    let seen = for_role(&e, &guest());
    let want = env(lease(role(HostRole::Public), vec![role(HostRole::Gateway), role(HostRole::Public)], Some(role(HostRole::Public))));
    assert_eq!(*seen, want);
}

/// A router that says all it can.
fn router_facts() -> crate::model::RouterFactsEvent {
    use crate::model::{NoFactCause, NoFacts, RouterConnection, RouterFactsEvent};
    RouterFactsEvent {
        iface: Some("eth0".into()),
        nat: Some(true),
        connection: Some(RouterConnection::Routed),
        idle_disconnect_s: Some(0),
        port_rules: Some(64),
        port_rules_at_least: true,
        ipv6_firewall: Some(false),
        ipv6_pinholes: Some(true),
        restart_number: Some(7),
        no_value: NoFacts { outside_addr: Some(NoFactCause::Refused), ..Default::default() },
    }
}

/// Task 0687: a guest gets the path only: no hash, no count of open ports, no state of the firewall, no restart
/// number, and not which of them the router has.
#[test]
fn a_guest_gets_nothing_of_what_the_router_says() {
    let mine = Some("eth0".to_string());
    let facts = env(EventKind::RouterFacts(router_facts()));
    assert_eq!(*for_role(&facts, &Reader::Owner), facts);
    assert_eq!(
        *for_role(&facts, &guest()),
        env(EventKind::RouterFacts(crate::model::RouterFactsEvent { iface: mine, ..Default::default() }))
    );

    let mut outside = public_addr("0123456789abcdef");
    let EventKind::PublicAddr(p) = &mut outside else { unreachable!() };
    p.source = crate::model::PublicAddrSource::Upnp;
    assert!(!json(&for_role(&env(outside), &guest())).contains("0123456789abcdef"));
}

/// Review 0687 f1: the bundle of an outage, as the store writes it, has only the path of the event for a guest and
/// for the owner.
#[tokio::test]
async fn an_evidence_bundle_has_only_the_path_of_what_the_router_says() {
    use crate::api::tests::guest_routes::{FREE, body, fixture, meta};
    use crate::store::{evidence, synth::SynthSession};
    const ID: &str = "20260302T120000Z_Qfree_nook";
    let f = fixture().await;
    let data = f.state.data_dir.clone();
    let written = tokio::task::spawn_blocking(move || {
        let onset: chrono::DateTime<chrono::Utc> = "2026-03-02T12:02:00Z".parse().unwrap();
        let mut meta = meta(FREE);
        (meta.session, meta.started) = (ID.into(), onset - chrono::TimeDelta::seconds(120));
        let mut s = SynthSession::create(&data, &meta, meta.started).unwrap();
        s.write(onset, vec![Record::Event(EventKind::RouterFacts(router_facts()))]);
        s.finish().unwrap();
        let end = onset + chrono::TimeDelta::seconds(60);
        let t = evidence::Trigger {
            kind: crate::model::EvidenceKind::Outage,
            onset,
            end,
            paths: vec!["eth0".into()],
            network_caused: Some(true),
            live: None,
        };
        evidence::write_bundle_for_test(&data.join(ID), &t, end + chrono::TimeDelta::hours(1)).unwrap();
    });
    written.await.unwrap();
    for role in [Role::Owner, Role::View, Role::Anonymous] {
        let reader = Reader::of(&f.state, role).await;
        let (code, bundle) =
            body(&f.state, role, &format!("/api/sessions/{}/evidence/outage-20260302T120200Z", reader.session_id(ID))).await;
        assert_eq!(code, 200, "{role:?}: {bundle}");
        let text = bundle.to_string();
        assert!(text.contains(r#""type":"router_facts""#), "{role:?}: {text}");
        for key in ["nat", "connection", "idle_disconnect_s", "port_rules", "ipv6_firewall", "ipv6_pinholes", "restart_number", "no_value"]
        {
            assert!(!text.contains(&format!("\"{key}")), "{role:?} {key}: {text}");
        }
    }
}
