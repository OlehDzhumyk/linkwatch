//! Tests of the router audit: the adapters, their parsers and the target check.

use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[test]
fn host_validation_allows_local_and_blocks_public() {
    assert_eq!(validate_local_host("192.168.0.1").unwrap(), Ipv4Addr::new(192, 168, 0, 1));
    assert_eq!(validate_local_host("10.0.0.1").unwrap(), Ipv4Addr::new(10, 0, 0, 1));
    assert_eq!(validate_local_host("127.0.0.1").unwrap(), Ipv4Addr::LOCALHOST);
    assert!(validate_local_host("8.8.8.8").is_err());
    assert!(validate_local_host("1.1.1.1").is_err());
    assert!(validate_local_host("example.com").is_err());
}

#[test]
fn debug_redacts_secrets() {
    let req = RouterProbeRequest {
        adapter: RouterAdapterKind::Auto,
        host: Some("192.168.0.1".into()),
        username: Some("admin".into()),
        password: Some("supersecret".into()),
        community: Some("privatecomm".into()),
    };
    let s = format!("{req:?}");
    assert!(!s.contains("supersecret") && !s.contains("privatecomm"));
    assert!(s.contains("[redacted]"));
}

#[test]
fn digest_auth_matches_rfc2617_example() {
    let hdr = "Digest realm=\"testrealm@host.com\", qop=\"auth,auth-int\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"";
    let ch = parse_digest_challenge(hdr).unwrap();
    let auth = digest_auth_header("GET", "/dir/index.html", "Mufasa", "Circle Of Life", &ch, "0a4f113b").unwrap();
    assert!(auth.contains("response=\"6629fae49393a05397450978507c4ef1\""), "{auth}");
    assert!(auth.contains("opaque=\"5ccc069c403ebaf9f0171e9517f40e41\""), "{auth}");
}

#[test]
fn parses_openwrt_and_html_title() {
    let board = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "result": [0, { "model": "Example Router A1", "kernel": "6.6.10", "release": { "description": "OpenWrt 24.10.0 r28000" } }]
    });
    assert_eq!(
        parse_openwrt_board(&board),
        (Some("Example Router A1".into()), Some("OpenWrt 24.10.0 r28000".into()), Some("6.6.10".into()))
    );
    assert_eq!(parse_html_title("<html><head><TITLE> Router Admin \n Panel </title></head></html>").as_deref(), Some("Router Admin Panel"));
}

#[test]
fn parses_mikrotik_uptime_and_json_and_adapter_kind() {
    assert_eq!(parse_mikrotik_uptime("3w2d4h15m10s"), Some(3 * 604_800 + 2 * 86_400 + 4 * 3_600 + 15 * 60 + 10));
    assert_eq!(parse_mikrotik_uptime("45s"), Some(45));
    assert_eq!(parse_mikrotik_uptime(""), None);
    assert_eq!(parse_mikrotik_uptime("bad"), None);

    let kind: RouterAdapterKind = serde_json::from_str("\"mikrotik\"").unwrap();
    assert_eq!(kind, RouterAdapterKind::Mikrotik);

    let res = serde_json::json!({
        "board-name": "hAP ax2",
        "version": "7.15.3 (stable)",
        "uptime": "1d2h3m",
        "architecture-name": "arm64",
        "cpu-load": "4",
        "free-memory": "536870912"
    });
    let rb = serde_json::json!({
        "model": "C52iG-5HaxD2HaxD",
        "current-firmware": "7.15.3",
        "upgrade-firmware": "7.16"
    });
    let out = parse_mikrotik_json(Some(&res), Some(&rb));
    assert_eq!(out.vendor.as_deref(), Some("MikroTik"));
    assert_eq!(out.model.as_deref(), Some("C52iG-5HaxD2HaxD"));
    assert_eq!(out.firmware.as_deref(), Some("7.15.3 (stable)"));
    assert_eq!(out.uptime_s, Some(86_400 + 7_200 + 180));
    assert!(out.details.iter().any(|d| d.label == "Free memory" && d.value == "512 MiB"));
}

/// Answers each HTTP request on a loopback port with `body`.
async fn http_server(body: String) -> u16 {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = l.accept().await {
            let _ = c.read(&mut [0u8; 2048]).await;
            let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nServer: httpd\r\n\r\n{body}").as_bytes()).await;
        }
    });
    port
}

/// Answers SNMP v2c GET: `sysDescr` and `sysName` with the given texts, any other OID with NULL.
/// It puts the value into a copy of the request. All lengths stay below 128 (one length byte).
async fn snmp_server(descr: &'static str, name: &'static str) -> u16 {
    let s = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = s.local_addr().unwrap().port();
    tokio::spawn(async move {
        let mut buf = [0u8; 512];
        while let Ok((n, from)) = s.recv_from(&mut buf).await {
            let mut msg = buf[..n].to_vec();
            let pdu = 7 + usize::from(msg[6]);
            let binds = pdu + 10 + usize::from(msg[pdu + 3]);
            msg[pdu] = 0xa2; // GetResponse
            let oid = msg.strip_suffix(&[5, 0]).expect("a GET ends with a NULL value").to_vec();
            let text = if oid.ends_with(&[1, 2, 1, 1, 1, 0]) {
                descr
            } else if oid.ends_with(&[1, 2, 1, 1, 5, 0]) {
                name
            } else {
                ""
            };
            if !text.is_empty() {
                msg = oid;
                msg.extend([4, text.len() as u8]);
                msg.extend(text.as_bytes());
                for len_at in [1, pdu + 1, binds + 1, binds + 3] {
                    msg[len_at] += text.len() as u8;
                }
            }
            let _ = s.send_to(&msg, from).await;
        }
    });
    port
}

/// Task 0579: the CVE form takes vendor, model and firmware from the audit, and a click sends them
/// to an outside service. A name that a person set on the device stays a labelled detail.
#[tokio::test]
async fn a_name_that_a_person_set_is_a_detail_and_never_a_cve_field() {
    let gw = Ipv4Addr::LOCALHOST;
    let xml = |model: &str| {
        format!(
            "<root><device><manufacturer>ExampleVendor</manufacturer>{model}<friendlyName>ExampleVendor Smith home</friendlyName></device></root>"
        )
    };
    let upnp = async |model: &str| {
        let port = http_server(xml(model)).await;
        run_upnp_adapter(gw, Some(&format!("http://127.0.0.1:{port}/igd.xml"))).await
    };
    let snmp_port = snmp_server("Linux smith-home 6.6.10", "Smith home").await;
    let http_port = http_server("<html><title>ExampleVendor Smith home</title></html>".into()).await;

    let cases = [
        ("UPnP friendlyName", upnp("").await, Some("ExampleVendor")),
        ("UPnP friendlyName", upnp("<modelName>GW-1000</modelName>").await, Some("ExampleVendor GW-1000")),
        ("SNMP sysName", run_snmp_adapter(gw, snmp_port, None).await, None),
        ("SNMP sysDescr", run_snmp_adapter(gw, snmp_port, None).await, None),
        ("Admin page title", run_http_adapter(gw, http_port, None, None).await, None),
    ];
    for (label, out, model) in cases {
        let mut audit = RouterAudit::default();
        merge_out(&mut audit, out, true);
        assert_eq!(audit.model.as_deref(), model, "{label}: {:?}", audit.warnings);
        for field in [&audit.vendor, &audit.model, &audit.firmware].into_iter().flatten() {
            assert!(!field.to_lowercase().contains("smith"), "{label}: {field}");
        }
        let detail = audit.details.iter().find(|d| d.label == label).unwrap_or_else(|| panic!("{label}: {:?}", audit.details));
        assert!(detail.value.to_lowercase().contains("smith"), "{label}: {}", detail.value);
    }
}
