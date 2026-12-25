//! What the router says next to its counters (task 0687), against a router on loopback.

use super::*;
use crate::Poller;
use crate::poll_time::Now;
use lw_config::Router as RouterConfig;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The pause of the default interval.
const PAUSE: Duration = Duration::from_secs(15);
const LINE: &str =
    "<service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType><controlURL>/i</controlURL></service>";
const V6: &str =
    "<service><serviceType>urn:schemas-upnp-org:service:WANIPv6FirewallControl:1</serviceType><controlURL>/f</controlURL></service>";
const COMMON: &str = "<service><serviceType>urn:schemas-upnp-org:service:WANCommonInterfaceConfig:1</serviceType>\
    <controlURL>/c</controlURL></service>";

fn ok(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\n\r\n{body}")
}

fn fault(code: u32) -> String {
    format!("HTTP/1.1 500 Error\r\n\r\n<errorCode>{code}</errorCode><errorDescription>x</errorDescription>")
}

fn rule(port: u32) -> String {
    ok(&format!("<NewRemoteHost></NewRemoteHost><NewExternalPort>{port}</NewExternalPort><NewProtocol>TCP</NewProtocol>"))
}

/// A usual router: NAT, two port rules, an IPv6 firewall.
fn usual(action: &str, index: u32) -> String {
    match action {
        "GET" => ok(&format!("<root>{COMMON}{LINE}{V6}</root>")),
        "GetStatusInfo" => ok("<NewConnectionStatus>Connected</NewConnectionStatus><NewUptime>5</NewUptime>"),
        "GetExternalIPAddress" => ok("<NewExternalIPAddress>100.64.3.9</NewExternalIPAddress>"),
        "GetNATRSIPStatus" => ok("<NewRSIPAvailable>0</NewRSIPAvailable><NewNATEnabled>1</NewNATEnabled>"),
        "GetConnectionTypeInfo" => ok("<NewConnectionType>IP_Routed</NewConnectionType>"),
        "GetIdleDisconnectTime" => ok("<NewIdleDisconnectTime>0</NewIdleDisconnectTime>"),
        "GetFirewallStatus" => ok("<FirewallEnabled>1</FirewallEnabled><InboundPinholeAllowed>0</InboundPinholeAllowed>"),
        "GetGenericPortMappingEntry" if index < 2 => rule(4000 + index),
        "GetGenericPortMappingEntry" => fault(713),
        _ => ok(""),
    }
}

type Answer = Box<dyn FnMut(&str, u32) -> String + Send>;

fn pass(now: &Mutex<Now>, time: Duration) {
    let mut now = now.lock().unwrap();
    now.real += time;
    now.awake += time;
}

struct Home {
    poller: Poller,
    cfg: RouterConfig,
    now: Arc<Mutex<Now>>,
    asked: Arc<Mutex<Vec<String>>>,
    answer: Arc<Mutex<Answer>>,
}

impl Home {
    async fn new(answer: impl FnMut(&str, u32) -> String + Send + 'static) -> Self {
        Self::slow(Duration::ZERO, answer).await
    }

    /// A router that needs `wait` on the clock of the poller for each answer, but not for those of the poll.
    async fn slow(wait: Duration, answer: impl FnMut(&str, u32) -> String + Send + 'static) -> Self {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let cfg = RouterConfig { upnp_url: Some(format!("http://{}/desc.xml", l.local_addr().unwrap())), ..Default::default() };
        let asked = Arc::new(Mutex::new(Vec::new()));
        let answer: Arc<Mutex<Answer>> = Arc::new(Mutex::new(Box::new(answer)));
        let (log, says) = (asked.clone(), answer.clone());
        let now = Arc::new(Mutex::new(Now { real: Duration::from_secs(9000), awake: Duration::from_secs(9000) }));
        let time = now.clone();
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
                let req = String::from_utf8_lossy(&req).into_owned();
                let action = req.split_once('#').map_or("GET", |(_, rest)| rest.split('"').next().unwrap()).to_string();
                let index = xml_tag_text(&req, "NewPortMappingIndex").map_or(0, |i| i.parse().unwrap());
                if req.contains("POST /i") && action != "GetStatusInfo" || req.contains("POST /f") {
                    pass(&time, wait);
                }
                log.lock().unwrap().push(action.clone());
                let reply = (says.lock().unwrap())(&action, index);
                let _ = c.write_all(reply.as_bytes()).await;
            }
        });
        let clock = now.clone();
        Self { poller: Poller::with_clock(move || *clock.lock().unwrap()), cfg, now, asked, answer }
    }

    async fn poll(&mut self) -> lw_model::RouterSample {
        self.poller.poll(Ipv4Addr::LOCALHOST, &self.cfg).await.unwrap()
    }

    async fn pause(&mut self) -> PauseRead {
        self.poll().await;
        self.poller.read_in_pause(PAUSE).await
    }

    fn pass(&self, secs: u64) {
        pass(&self.now, Duration::from_secs(secs));
    }

    /// How many times `action` was asked since the last call.
    fn count(&self, action: &str) -> usize {
        let mut asked = self.asked.lock().unwrap();
        let n = asked.iter().filter(|a| *a == action).count();
        asked.retain(|a| a != action);
        n
    }

    fn says(&self, answer: impl FnMut(&str, u32) -> String + Send + 'static) {
        *self.answer.lock().unwrap() = Box::new(answer);
    }
}

/// The facts of the first pause of a router that answers as the usual one but for `action`.
async fn facts_with(action: &'static str, reply: impl Fn(u32) -> String + Send + 'static) -> RouterFactsEvent {
    let mut home = Home::new(move |a, i| if a == action { reply(i) } else { usual(a, i) }).await;
    home.pause().await.facts.expect("a whole read")
}

const RULES: &str = "GetGenericPortMappingEntry";

#[tokio::test]
async fn a_usual_router_gives_the_full_set_one_time() {
    let mut home = Home::new(usual).await;
    let read = home.pause().await;
    assert_eq!(read.outside.map(OutsideAddr::raw), Some(Ipv4Addr::new(100, 64, 3, 9)));
    let want = RouterFactsEvent {
        iface: None,
        nat: Some(true),
        connection: Some(RouterConnection::Routed),
        idle_disconnect_s: Some(0),
        port_rules: Some(2),
        port_rules_at_least: false,
        ipv6_firewall: Some(true),
        ipv6_pinholes: Some(false),
        restart_number: None,
        // The address of the description comes from the config: there was no search.
        no_value: lw_model::NoFacts { restart_number: Some(NoFactCause::NotAsked), ..Default::default() },
    };
    assert_eq!(read.facts, Some(want));
    // The outside address is asked after each poll, the rest one time each hour, and the same set is not told again.
    home.count("GetNATRSIPStatus");
    home.count("GetExternalIPAddress");
    home.pass(3599);
    let read = home.pause().await;
    assert_eq!((home.count("GetNATRSIPStatus"), home.count("GetExternalIPAddress"), read.facts), (0, 1, None));
    home.pass(1);
    assert_eq!((home.pause().await.facts, home.count("GetNATRSIPStatus")), (None, 1));
    home.says(|a, i| if a == RULES && i > 0 { fault(713) } else { usual(a, i) });
    home.pass(3600);
    assert_eq!(home.pause().await.facts.map(|f| f.port_rules), Some(Some(1)), "a change is told");
}

/// I2: every action that the code can send, from the source and from the wire. Each one only reads.
#[tokio::test]
async fn the_code_can_send_only_these_read_actions() {
    let want = [
        "GetCommonLinkProperties",
        "GetConnectionTypeInfo",
        "GetExternalIPAddress",
        "GetFirewallStatus",
        "GetGenericPortMappingEntry",
        "GetIdleDisconnectTime",
        "GetNATRSIPStatus",
        "GetStatusInfo",
        "GetTotalBytesReceived",
        "GetTotalBytesSent",
        "GetTotalPacketsReceived",
        "GetTotalPacketsSent",
    ];
    assert!(want.iter().all(|name| name.starts_with("Get")));
    let mut named: Vec<&str> = include_str!("soap.rs").lines().filter_map(|l| l.split_once("=> \"")?.1.strip_suffix("\",")).collect();
    named.sort_unstable();
    assert_eq!(named, want, "the names in the source");

    let mut home = Home::new(usual).await;
    home.pause().await;
    let mut sent = home.asked.lock().unwrap().clone();
    sent.retain(|a| a != "GET");
    sent.sort_unstable();
    sent.dedup();
    assert_eq!(sent, want, "the names on the wire");
}

/// I3: the causes are not mixed, and none of them is a 0 or "off".
#[tokio::test]
async fn refused_silent_empty_and_off_are_four_things() {
    let rows = [
        ("no such action", fault(401), None, Some(NoFactCause::Refused)),
        ("not implemented", fault(602), None, Some(NoFactCause::Refused)),
        ("not authorized", fault(606), None, Some(NoFactCause::Refused)),
        ("forbidden", "HTTP/1.1 403 No\r\n\r\n".into(), None, Some(NoFactCause::Refused)),
        ("failed now", fault(501), None, Some(NoFactCause::NoValue)),
        ("an error of the server", "HTTP/1.1 500 No\r\n\r\n".into(), None, Some(NoFactCause::NoValue)),
        ("no HTTP", "hello".into(), None, Some(NoFactCause::NoValue)),
        ("no value", ok(""), None, Some(NoFactCause::NoValue)),
        ("silent", String::new(), None, Some(NoFactCause::NoAnswer)),
        ("off", ok("<FirewallEnabled>0</FirewallEnabled>"), Some(false), None),
    ];
    for (case, reply, want, why) in rows {
        let f = facts_with("GetFirewallStatus", move |_| reply.clone()).await;
        assert_eq!((f.ipv6_firewall, f.no_value.ipv6_firewall), (want, why), "{case}");
        assert_eq!((f.nat, f.port_rules), (Some(true), Some(2)), "{case}: the other values stay");
    }
    let mut home = Home::new(|a, i| if a == "GET" { ok(&format!("<root>{COMMON}{LINE}</root>")) } else { usual(a, i) }).await;
    let f = home.pause().await.facts.unwrap();
    assert_eq!((f.ipv6_firewall, f.no_value.ipv6_firewall), (None, Some(NoFactCause::NotOffered)));
    assert_eq!(home.count("GetFirewallStatus"), 0);
}

/// I3: a refusal holds for the run, no answer does not. A new poller is a new run.
#[tokio::test]
async fn a_refused_action_is_not_asked_again_in_the_run() {
    for (reply, again) in [(fault(401), 0), (fault(501), 1), (String::new(), 1)] {
        let mut home = Home::new(move |a, i| match a {
            "GetNATRSIPStatus" | "GetExternalIPAddress" | RULES => reply.clone(),
            _ => usual(a, i),
        })
        .await;
        for want in [1, again, again] {
            home.pause().await;
            let got = ["GetNATRSIPStatus", "GetExternalIPAddress", RULES].map(|a| home.count(a));
            assert_eq!(got, [want; 3]);
            home.pass(3600);
        }
        home.poller = Poller::new();
        home.pause().await;
        assert_eq!(home.count("GetNATRSIPStatus"), 1, "the next run asks again");
    }
}

/// H1, H2 and I4: the count is a count only when the list came to its end.
#[tokio::test]
async fn the_count_of_rules_is_whole_or_absent() {
    let list = |len: u32| move |i| if i < len { rule(4000 + i) } else { fault(713) };
    for (len, count, at_least) in [(0, 0, false), (1, 1, false), (63, 63, false), (64, 64, true), (1000, 64, true)] {
        let f = facts_with(RULES, list(len)).await;
        assert_eq!((f.port_rules, f.port_rules_at_least, f.no_value.port_rules), (Some(count), at_least, None), "{len} rules");
    }
    type Reply = fn(u32) -> String;
    let bad: [(&str, Reply, NoFactCause); 5] = [
        ("an error in the middle", |i| if i < 5 { rule(i) } else { fault(501) }, NoFactCause::NoValue),
        ("silence in the middle", |i| if i < 5 { rule(i) } else { String::new() }, NoFactCause::NoAnswer),
        ("a refusal in the middle", |i| if i < 5 { rule(i) } else { fault(606) }, NoFactCause::Refused),
        ("the same rule each time", |_| rule(4000), NoFactCause::NoValue),
        ("an answer without a rule", |_| ok(""), NoFactCause::NoValue),
    ];
    for (case, reply, why) in bad {
        let f = facts_with(RULES, reply).await;
        assert_eq!((f.port_rules, f.port_rules_at_least, f.no_value.port_rules), (None, false, Some(why)), "{case}");
    }
}

/// I4: 64 requests, and no more for one hour, also when the router comes back at a new address.
#[tokio::test]
async fn an_endless_list_costs_64_requests_each_hour() {
    let endless = |a: &str, i: u32| if a == RULES { rule(i) } else { usual(a, i) };
    let mut home = Home::new(endless).await;
    home.pause().await;
    assert_eq!(home.count(RULES), 64);
    home.pass(1800);
    home.pause().await;
    assert_eq!(home.count(RULES), 0);

    // H5: the same run finds the router at a new address. The other values are read again at once.
    let mut moved = Home::new(endless).await;
    std::mem::swap(&mut moved.poller, &mut home.poller);
    moved.now = home.now.clone();
    moved.poller.endpoints = None;
    let f = moved.pause().await.facts.expect("another set: nobody knows the rules");
    assert_eq!((moved.count("GetNATRSIPStatus"), moved.count(RULES)), (1, 0));
    assert_eq!((f.nat, f.port_rules, f.no_value.port_rules), (Some(true), None, Some(NoFactCause::NotAsked)));
    moved.pass(3600);
    assert_eq!(moved.pause().await.facts.unwrap().port_rules, Some(64));
    assert_eq!(moved.count(RULES), 64);
}

/// I4 and H2: with a slow router the requests end before the pause does, and the read goes on in the next pauses.
#[tokio::test]
async fn a_slow_router_does_not_take_more_than_the_pause() {
    let pause = HTTP_TIMEOUT + Duration::from_millis(300);
    let mut home = Home::slow(Duration::from_millis(400), usual).await;
    home.poll().await;
    let mut steps = Vec::new();
    for _ in 0..3 {
        let start = home.now.lock().unwrap().awake;
        let read = home.poller.read_in_pause(pause).await;
        let took = home.now.lock().unwrap().awake - start;
        assert!(took <= pause, "{took:?}");
        assert_eq!(read.facts, None, "the read is not whole yet");
        steps.push([home.count("GetExternalIPAddress"), home.count("GetNATRSIPStatus")]);
    }
    // The address took the first pause, so the hourly read goes first in the next one.
    assert_eq!(steps, [[1, 0], [0, 1], [1, 0]]);
    // A pause that is shorter than the limit of one request has none.
    let read = home.poller.read_in_pause(HTTP_TIMEOUT / 2).await;
    assert_eq!((read.outside, home.count("GetExternalIPAddress")), (None, 0));
}

/// H3: only an address that a home can have outside is one.
#[test]
fn a_text_that_is_no_outside_address_is_absent() {
    let of = |text: &str| outside_of(&format!("<NewExternalIPAddress>{text}</NewExternalIPAddress>")).map(|a| a.raw().to_string());
    for text in
        ["", " ", "0.0.0.0", "255.255.255.255", "127.0.0.1", "169.254.1.1", "2001:db8::7", "none", "8.8.8", "8.8.8.8:80", "192.0.2.7"]
    {
        assert_eq!(of(text), None, "{text}");
    }
    for text in ["8.8.4.4", "100.64.0.1", "100.127.255.254", "10.77.0.2"] {
        assert_eq!(of(text), Some(text.to_string()));
    }
}

/// H4: each other number is told, also a lower one, with the values of the last read. The same number is not told.
#[tokio::test]
async fn another_restart_number_is_told_at_once() {
    let mut home = Home::new(usual).await;
    let numbers = [Ok(7), Ok(7), Ok(3), Err(NoFactCause::NotOffered)];
    let mut told = Vec::new();
    for number in numbers {
        home.poll().await;
        home.poller.restart_number = number;
        let facts = home.poller.read_in_pause(PAUSE).await.facts;
        told.push(facts.map(|f| (f.restart_number, f.no_value.restart_number, f.port_rules)));
    }
    let row = |n, why| Some((n, why, Some(2)));
    assert_eq!(told, [row(Some(7), None), None, row(Some(3), None), row(None, Some(NoFactCause::NotOffered))]);
}

/// The Rejects line: one address in each answer and in each error of the router. No text of this crate has it.
#[tokio::test]
async fn an_address_in_each_answer_and_error_is_in_no_text() {
    const ADDR: &str = "10.77.0.2";
    let tags = ["NewWANAccessType", "NewPhysicalLinkStatus", "NewConnectionStatus", "NewLastConnectionError", "NewConnectionType"]
        .into_iter()
        .chain(["NewNATEnabled", "NewIdleDisconnectTime", "FirewallEnabled", "NewExternalIPAddress", "NewInternalClient"]);
    let body: String = tags.map(|t| format!("<{t}>{ADDR}</{t}>")).chain(["<NewUptime>5</NewUptime>".into()]).collect();
    let desc =
        ok(&format!("<root><friendlyName>{ADDR}</friendlyName><presentationURL>http://{ADDR}/</presentationURL>{COMMON}{LINE}{V6}</root>"));
    let (d, b) = (desc.clone(), body.clone());
    let mut home = Home::new(move |a, i| match a {
        "GET" => d.clone(),
        RULES if i < 2 => ok(&format!("{b}<NewExternalPort>{i}</NewExternalPort>")),
        RULES => fault(713),
        _ => ok(&b),
    })
    .await;
    let sample = home.poll().await;
    let read = home.poller.read_in_pause(PAUSE).await;
    assert!(read.outside.is_some() && read.facts.as_ref().is_some_and(|f| f.port_rules == Some(2)), "{read:?}");
    let mut texts = vec![format!("{sample:?}"), format!("{read:?}")];
    for head in [format!("500 {ADDR}"), ADDR.to_string()] {
        let (d, reply) = (desc.clone(), format!("HTTP/1.1 {head}\r\nServer: {ADDR}\r\n\r\n<errorDescription>{ADDR}</errorDescription>"));
        home.says(move |a, _| if a == "GET" { d.clone() } else { reply.clone() });
        texts.push(format!("{:#}", home.poller.poll(Ipv4Addr::LOCALHOST, &home.cfg).await.unwrap_err()));
        home.pass(3600);
        texts.push(format!("{:?}", home.poller.read_in_pause(PAUSE).await));
        // The error of the description too: a new run asks for it first.
        let error = format!("HTTP/1.1 {head}\r\n\r\n{ADDR}");
        let new = Home::new(move |_, _| error.clone()).await;
        texts.push(format!("{:#}", Poller::new().poll(Ipv4Addr::LOCALHOST, &new.cfg).await.unwrap_err()));
    }
    for text in texts {
        assert!(!text.contains(ADDR), "{text}");
    }
}

/// H5: the requests in the pause change neither the rates nor the reset mark, and a failed poll keeps the reader.
#[tokio::test]
async fn the_counters_are_as_without_the_other_requests() {
    let mut seen = Vec::new();
    for more in [false, true] {
        let mut total = 5_000_000_000u64;
        let mut home = Home::new(move |a, i| {
            if a == "GetTotalBytesReceived" {
                total += 15_000_000;
                return ok(&format!("<NewTotalBytesReceived>{total}</NewTotalBytesReceived>"));
            }
            usual(a, i)
        })
        .await;
        let mut rows = Vec::new();
        for _ in 0..3 {
            let s = home.poll().await;
            rows.push((s.wan_rx_mbps, s.no_rate, s.counter_reset));
            if more {
                home.poller.read_in_pause(PAUSE).await;
            }
            home.pass(15);
        }
        seen.push(rows);
    }
    assert_eq!(seen[1][2].0, Some(8.0));
    assert_eq!(seen[0], seen[1]);
}
