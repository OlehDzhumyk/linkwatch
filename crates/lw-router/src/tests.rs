//! Tests of the UPnP client: SSDP, HTTP, IGD XML and counters.

use super::*;

#[tokio::test]
async fn oversized_http_response_is_refused() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut c, _) = l.accept().await.unwrap();
        let mut req = [0u8; 1024];
        let _ = c.read(&mut req).await;
        let body = vec![b'x'; MAX_HTTP_BYTES + 10];
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
        let _ = c.write_all(head.as_bytes()).await;
        let _ = c.write_all(&body).await;
    });
    let url = parse_http_url(&format!("http://127.0.0.1:{port}/desc.xml")).unwrap();
    let err = http_get(&url, Duration::from_secs(3)).await.unwrap_err();
    assert!(format!("{err:#}").contains("larger than"), "{err:#}");
}

#[test]
fn ssdp_location_filters_to_gateway_ip() {
    let gw = Ipv4Addr::new(192, 168, 0, 1);
    let good = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nlocation: http://192.168.0.1:49152/igd.xml\r\n\r\n";
    assert_eq!(ssdp_location(good, gw).as_deref(), Some("http://192.168.0.1:49152/igd.xml"));
    let stranger = "HTTP/1.1 200 OK\r\nLOCATION: http://192.168.0.99:8080/igd.xml\r\n\r\n";
    assert_eq!(ssdp_location(stranger, gw), None);
}

#[test]
fn igd_xml_and_soap_parsing() {
    let xml = r#"<?xml version="1.0"?>
<root><device>
  <deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:1</deviceType>
  <manufacturer>ExampleVendor</manufacturer>
  <modelName>GW-1000</modelName>
  <deviceList><device>
<deviceType>urn:schemas-upnp-org:device:WANDevice:1</deviceType>
<modelName>IgnoredSubDevice</modelName>
<serviceList><service>
  <serviceType>urn:schemas-upnp-org:service:WANCommonInterfaceConfig:1</serviceType>
  <controlURL>/upnp/control/WANCommon0</controlURL>
</service></serviceList>
<deviceList><device>
  <serviceList><service>
    <serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>
    <controlURL>/upnp/control/WANIPConn0</controlURL>
  </service></serviceList>
</device></deviceList>
  </device></deviceList>
</device></root>"#;
    let base = parse_http_url("http://192.168.0.1:49152/igd.xml").unwrap();
    let eps = parse_igd_xml(xml, &base);
    assert_eq!(eps.model.as_deref(), Some("ExampleVendor GW-1000"));
    assert_eq!(eps.wan_common, Some(("urn:schemas-upnp-org:service:WANCommonInterfaceConfig:1".into(), "/upnp/control/WANCommon0".into())));
    assert_eq!(eps.wan_conn, Some(("urn:schemas-upnp-org:service:WANIPConnection:1".into(), "/upnp/control/WANIPConn0".into())));

    // A name that a person set is never a model: the live view and the CVE form show the model (task 0579).
    let named = xml.replace("<modelName>GW-1000</modelName>", "<friendlyName>ExampleVendor Smith home</friendlyName>");
    let eps = parse_igd_xml(&named, &base);
    assert_eq!(eps.model.as_deref(), Some("ExampleVendor"));
    assert_eq!(eps.friendly_name.as_deref(), Some("ExampleVendor Smith home"));

    let soap = "<s:Body><u:GetStatusInfoResponse><NewConnectionStatus>Connected</NewConnectionStatus><NewLastConnectionError>ERROR_NONE</NewLastConnectionError><NewUptime>4200</NewUptime></u:GetStatusInfoResponse></s:Body>";
    assert_eq!(xml_tag_text(soap, "NewConnectionStatus").as_deref(), Some("Connected"));
    assert_eq!(xml_tag_text(soap, "NewUptime").as_deref(), Some("4200"));
}

#[test]
fn http_chunked_and_counter_deltas() {
    let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
    let (code, _, body) = parse_http_raw(raw).unwrap();
    assert_eq!(code, 200);
    assert_eq!(body, "hello world");

    assert_eq!(counter_delta(1_000, 16_000, 15.0, 1e9), CounterDelta::Rate(1000.0));
    assert_eq!(counter_delta(i32::MAX as u64, i32::MAX as u64, 15.0, 1e9), CounterDelta::Saturated);
    assert_eq!(counter_delta(u32::MAX as u64, u32::MAX as u64, 15.0, 1e9), CounterDelta::Saturated);
    // 32-bit wraparound
    assert_eq!(counter_delta(u32::MAX as u64 - 99, 900, 10.0, 1e9), CounterDelta::Rate(100.0));
    // Bogus jump above max_rate
    assert_eq!(counter_delta(0, 10_000_000_000_000, 1.0, 1e9), CounterDelta::Reset);
}

/// Task 0667: what one poll of [`router_of`] gives.
async fn poll_of(common: &'static str, conn: &'static str) -> anyhow::Result<RouterSample> {
    Poller::new().poll(Ipv4Addr::LOCALHOST, &router_of(common, conn).await).await
}

/// A router on loopback that has the description, and answers the actions of the first service with `common`
/// and that of the second one with `conn`.
async fn router_of(common: &'static str, conn: &'static str) -> RouterConfig {
    const DESC: &str = "HTTP/1.1 200 OK\r\n\r\n<root><service>\
        <serviceType>urn:schemas-upnp-org:service:WANCommonInterfaceConfig:1</serviceType><controlURL>/c</controlURL></service><service>\
        <serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType><controlURL>/i</controlURL></service></root>";
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upnp_url = Some(format!("http://{}/desc.xml", l.local_addr().unwrap()));
    tokio::spawn(async move {
        while let Ok((mut c, _)) = l.accept().await {
            let mut req = Vec::new();
            while !(req.starts_with(b"GET") && req.ends_with(b"\r\n\r\n")) && !req.ends_with(b"Envelope>") {
                let mut part = [0u8; 2048];
                match c.read(&mut part).await {
                    Ok(n) if n > 0 => req.extend(&part[..n]),
                    _ => break,
                }
            }
            let answer = match &req {
                r if r.starts_with(b"GET") => DESC,
                r if r.starts_with(b"POST /c") => common,
                _ => conn,
            };
            let _ = c.write_all(answer.as_bytes()).await;
        }
    });
    RouterConfig { upnp_url, ..Default::default() }
}

/// The four totals of a poll. Each action finds its own tag.
const TOTALS: &str = "HTTP/1.1 200 OK\r\n\r\n<NewTotalBytesReceived>70</NewTotalBytesReceived>\
    <NewTotalBytesSent>60</NewTotalBytesSent><NewTotalPacketsReceived>7</NewTotalPacketsReceived>\
    <NewTotalPacketsSent>6</NewTotalPacketsSent>";

/// Task 0824: each total that can decide `counter_reset` is in the sample.
#[tokio::test]
async fn a_poll_stores_the_packet_totals_too() {
    let s = poll_of(TOTALS, "").await.unwrap();
    assert_eq!([s.wan_rx_bytes, s.wan_tx_bytes, s.wan_rx_pkts, s.wan_tx_pkts], [Some(70), Some(60), Some(7), Some(6)]);
}

/// Task 0824: the poller takes the time before and after the requests. The totals of a poll with a sleep in it
/// are from an unknown time: the poll and the next one have no rate.
#[tokio::test]
async fn a_poll_with_a_sleep_in_it_gives_no_rate_until_the_second_poll_after_it() {
    let night = 8 * 3600;
    // The start and the end of each poll: seconds awake, seconds asleep.
    let times = [[(0, 0), (1, 0)], [(15, 0), (16, 0)], [(30, 0), (31, night)], [(45, night), (46, night)], [(60, night), (61, night)]];
    let reads = std::sync::Mutex::new(times.into_iter().flatten());
    let mut poller = Poller::with_clock(move || {
        let (awake, asleep) = reads.lock().unwrap().next().unwrap();
        Now { real: Duration::from_secs(awake + asleep), awake: Duration::from_secs(awake) }
    });
    let cfg = router_of(TOTALS, "").await;
    let mut rates = Vec::new();
    for _ in times {
        rates.push(poller.poll(Ipv4Addr::LOCALHOST, &cfg).await.unwrap().wan_rx_mbps);
    }
    assert_eq!(rates, [None, Some(0.0), None, None, Some(0.0)]);
}

/// Task 0667: a poll is a read only when a value came. The error says whether the router answered.
#[tokio::test]
async fn a_poll_without_a_value_is_an_error_that_says_if_an_answer_came() {
    let rows = [
        ("a page of the login", "HTTP/1.1 200 OK\r\n\r\n<html><title>Login</title></html>", true),
        ("a total that is no number", "HTTP/1.1 200 OK\r\n\r\n<NewTotalBytesSent>many</NewTotalBytesSent>", true),
        ("an error of the server", "HTTP/1.1 500 Error\r\n\r\n", true),
        ("no HTTP", "hello", true),
        ("a chunk that is cut off", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nff\r\nab", true),
        ("the connection closes without a byte", "", false),
    ];
    for (case, answer, came) in rows {
        let e = poll_of(answer, answer).await.expect_err(case);
        assert_eq!(e.is::<BadAnswer>(), came, "{case}: {e:#}");
    }
    let e = poll_of("", "HTTP/1.1 500 Error\r\n\r\n").await.expect_err("silence, then an error");
    assert!(e.is::<BadAnswer>(), "one answer came: {e:#}");
    let ok = poll_of("", "HTTP/1.1 200 OK\r\n\r\n<NewLastConnectionError>ERROR_NONE</NewLastConnectionError>").await.unwrap();
    assert_eq!(ok.last_error, None, "the router says that it has no error: a value");
}

/// Task 0667: the first bytes came, then nothing until the time limit.
#[tokio::test]
async fn an_answer_that_stops_is_an_answer() {
    for (part, came) in [("HTTP/1.1 200 OK\r\n", true), ("", false)] {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = parse_http_url(&format!("http://{}/d", l.local_addr().unwrap())).unwrap();
        let server = async {
            let (mut c, _) = l.accept().await.unwrap();
            c.write_all(part.as_bytes()).await.unwrap();
            std::future::pending::<()>().await;
        };
        let got = tokio::select! {
            got = http_get(&url, Duration::from_millis(300)) => got,
            () = server => unreachable!(),
        };
        assert_eq!(got.unwrap_err().is::<BadAnswer>(), came, "{part:?}");
    }
}
