//! Task 0462 design choice: the read cost of the IPv6 fields of ADR 0012 in `Sample` and
//! `LinkState`, as one `#[serde(flatten)]` struct per type or as direct fields. Run on purpose:
//! `cargo test --release -p lw-session v6_read_cost -- --ignored --nocapture`
//!
//! The session is 2 days of 2 paths at 1 s (345 600 sample lines). Each form parses the same lines
//! through an envelope like the stored one (`#[serde(flatten)]` record, tag `type`): once lines
//! without IPv6 fields (every session before task 0462), once lines with all of them.

use super::*;
use serde::Deserialize;
use std::net::{Ipv4Addr, Ipv6Addr};

const LINES: usize = 2 * 86_400 * 2;

#[derive(Deserialize)]
struct Env<R> {
    #[expect(dead_code, reason = "parsed, as the stored envelope")]
    v: u32,
    #[expect(dead_code, reason = "parsed, as the stored envelope")]
    run: String,
    #[expect(dead_code, reason = "parsed, as the stored envelope")]
    seq: u64,
    #[expect(dead_code, reason = "parsed, as the stored envelope")]
    ts: chrono::DateTime<chrono::Utc>,
    #[expect(dead_code, reason = "parsed, as the stored envelope")]
    mono_ns: u64,
    #[serde(flatten)]
    #[expect(dead_code, reason = "parsed only")]
    rec: R,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Rec<S> {
    Sample(S),
}

/// The fields of `Sample` today, as a macro so that both forms have them.
macro_rules! sample_form {
    ($name:ident, $link:ty, { $($extra:tt)* }) => {
        #[derive(Deserialize)]
        #[expect(dead_code, reason = "parsed only")]
        struct $name {
            iface: String,
            role: IfaceRole,
            link: $link,
            gw: Option<ProbeResult>,
            isp: Option<ProbeResult>,
            net: MultiResult,
            tcp: Option<MultiResult>,
            dns: Option<ProbeResult>,
            #[serde(default)]
            dns_class: Option<DnsClass>,
            #[serde(default)]
            dns_answer: Option<DnsAnswer>,
            #[serde(default)]
            dns_used: Option<bool>,
            rx_delta: u64,
            tx_delta: u64,
            state: PathState,
            speedtest_active: bool,
            #[serde(default)]
            overrun: bool,
            #[serde(default)]
            scan_active: bool,
            #[serde(default)]
            t: Option<chrono::DateTime<chrono::Utc>>,
            #[serde(default)]
            freq_mhz: Option<u32>,
            #[serde(default)]
            pkt_delta: Option<u64>,
            $($extra)*
        }
    };
}

macro_rules! link_form {
    ($name:ident, { $($extra:tt)* }) => {
        #[derive(Deserialize)]
        #[expect(dead_code, reason = "parsed only")]
        struct $name {
            present: bool,
            up: bool,
            carrier: bool,
            ipv4: Option<Ipv4Addr>,
            prefix_len: Option<u8>,
            gateway: Option<Ipv4Addr>,
            rx_bytes: u64,
            tx_bytes: u64,
            $($extra)*
        }
    };
}

link_form!(LinkDirect, {
    #[serde(default)]
    ipv6: Option<Ipv6Addr>,
    #[serde(default)]
    ipv6_dad_failed: bool,
    #[serde(default)]
    gateway6: Option<Ipv6Addr>,
});

#[derive(Deserialize, Default)]
#[expect(dead_code, reason = "parsed only")]
struct Link6 {
    #[serde(default)]
    ipv6: Option<Ipv6Addr>,
    #[serde(default)]
    ipv6_dad_failed: bool,
    #[serde(default)]
    gateway6: Option<Ipv6Addr>,
}

link_form!(LinkFlat, {
    #[serde(flatten)]
    v6: Link6,
});

sample_form!(SampleDirect, LinkDirect, {
    #[serde(default)]
    gw6: Option<ProbeResult>,
    #[serde(default)]
    net6: Option<MultiResult>,
    #[serde(default)]
    tcp6: Option<MultiResult>,
    #[serde(default)]
    dns6: Option<ProbeResult>,
    #[serde(default)]
    state6: Option<PathState>,
});

#[derive(Deserialize, Default)]
#[expect(dead_code, reason = "parsed only")]
struct Sample6 {
    #[serde(default)]
    gw6: Option<ProbeResult>,
    #[serde(default)]
    net6: Option<MultiResult>,
    #[serde(default)]
    tcp6: Option<MultiResult>,
    #[serde(default)]
    dns6: Option<ProbeResult>,
    #[serde(default)]
    state6: Option<PathState>,
}

sample_form!(SampleFlat, LinkFlat, {
    #[serde(flatten)]
    v6: Sample6,
});

/// One stored sample line of second `i`; `v6` adds every IPv6 field of ADR 0012.
fn line(i: usize, v6: bool) -> String {
    let iface = if i.is_multiple_of(2) { "wlo1" } else { "eth0" };
    let (link6, s6) = if v6 {
        (
            r#","ipv6":"2001:db8::10","gateway6":"fe80::1""#,
            r#","gw6":{"ok":true,"rtt_ms":2.1},"net6":{"ok":2,"of":2,"rtt_ms":14.2},"tcp6":{"ok":1,"of":1,"rtt_ms":15.0},"dns6":{"ok":true,"rtt_ms":9.5},"state6":"ok""#,
        )
    } else {
        ("", "")
    };
    format!(
        r#"{{"v":1,"run":"r","seq":{i},"ts":"2026-12-01T00:00:00.000Z","mono_ns":{i},"type":"sample","iface":"{iface}","role":"wifi","link":{{"present":true,"up":true,"carrier":true,"ipv4":"192.0.2.10","prefix_len":24,"gateway":"192.0.2.1","rx_bytes":1000,"tx_bytes":2000{link6}}},"gw":{{"ok":true,"rtt_ms":2.0}},"net":{{"ok":3,"of":3,"rtt_ms":15.1}},"dns":{{"ok":true,"rtt_ms":9.0,"server":"192.0.2.53"}},"dns_class":"public","dns_answer":"ok","dns_used":false,"rx_delta":10,"tx_delta":20,"state":"ok","speedtest_active":false,"t":"2026-12-01T00:00:00.000Z","freq_mhz":5180,"pkt_delta":3{s6}}}"#
    )
}

/// Seconds to parse every line of `lines` as `T`; panics on a line that does not parse.
fn parse_all<T: serde::de::DeserializeOwned>(lines: &[String]) -> f64 {
    let start = std::time::Instant::now(); // ak-allow(test-wall-clock): an ignored measurement, no assert until 2027-03-01
    for l in lines {
        let _: T = serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}"));
    }
    start.elapsed().as_secs_f64() // ak-allow(test-wall-clock): an ignored measurement, no assert until 2027-03-01
}

/// The parse times (s) of the three forms for old lines and for IPv6 lines, best of 3 rounds.
pub(super) fn measure() -> String {
    let mut out = String::new();
    for v6 in [false, true] {
        let lines: Vec<String> = (0..LINES).map(|i| line(i, v6)).collect();
        // Rounds of the three forms in turn, so a busy host slows each form alike; the best round counts.
        let (mut today, mut direct, mut flat) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
        for _ in 0..3 {
            today = today.min(parse_all::<Envelope>(&lines));
            direct = direct.min(parse_all::<Env<Rec<SampleDirect>>>(&lines));
            flat = flat.min(parse_all::<Env<Rec<SampleFlat>>>(&lines));
        }
        out.push_str(&format!(
            "{} lines {}: today {today:.3} s, direct {direct:.3} s, flatten {flat:.3} s (flatten/direct {:.2}); ",
            LINES,
            if v6 { "with IPv6 fields" } else { "without IPv6 fields" },
            flat / direct
        ));
    }
    out
}

#[test]
#[ignore = "perf measurement; run explicitly"]
fn v6_read_cost() {
    println!("v6 read cost: {}", measure());
}
