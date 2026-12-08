//! `linkwatch check --deep`: about 10 s of active self-tests on top of `check`
//! (docs/HOST-ISOLATION-SCENARIOS.md section 3.1).
//!
//! 1. Timer wake-up jitter of this host (H1): the scheduler must wake the probe loop on time.
//! 2. Loopback ICMP RTT (H1): the host's own network stack must answer in well under 2 ms.
//! 3. CPU / IO pressure (Linux PSI, H1, H11).
//! 4. Path proof per interface (H8, B11): echo replies to the gateway must arrive on the
//!    interface that sent the request, not on the other one.

use super::{Item, Level, item, net, preflight_net};
use crate::limits::{PING_TIMEOUT_MS, PROOF_BURST, PROOF_BURST_MIN};
use lw_model::{IfaceRole, as_v4};
use lw_sense::probe;
use lw_sense::run_counters::Psi;
use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

/// Value at quantile `q` (0..=1) of `v` (sorted in place). `None` for an empty slice.
pub(super) fn quantile(v: &mut [f64], q: f64) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let i = ((v.len() - 1) as f64 * q.clamp(0.0, 1.0)).round() as usize;
    Some(v[i])
}

pub async fn deep(ifaces: &[(String, IfaceRole)], gateway: Option<IpAddr>) -> Vec<Item> {
    let gateway = gateway.and_then(as_v4);
    let mut out = vec![timer_jitter().await, loopback_rtt().await];
    out.extend(pressure(std::path::Path::new("/proc/pressure")));
    out.extend(path_proofs(ifaces, gateway).await);
    out
}

/// The path proof of every monitored interface.
async fn path_proofs(ifaces: &[(String, IfaceRole)], gateway: Option<Ipv4Addr>) -> Vec<Item> {
    // Only read: `check` prints the line itself. The path proof needs it to code a silent gateway.
    let mut permission = Vec::new();
    preflight_net::icmp_permission(&mut permission);
    let mut out = Vec::new();
    for (name, _) in ifaces {
        let others: Vec<&str> = ifaces.iter().map(|(n, _)| n.as_str()).filter(|n| n != name).collect();
        out.extend(path_proof(&permission, name, &others, gateway).await);
    }
    out
}

/// H1: 100 sleeps of 20 ms; how late does the host wake us?
async fn timer_jitter() -> Item {
    let mut late = Vec::with_capacity(100);
    for _ in 0..100 {
        let t = Instant::now();
        tokio::time::sleep(Duration::from_millis(20)).await;
        late.push((t.elapsed().as_secs_f64() * 1e3 - 20.0).max(0.0));
    }
    let max = late.iter().copied().fold(0.0, f64::max);
    let p99 = quantile(&mut late, 0.99).unwrap_or(0.0);
    let lvl = if p99 >= 20.0 {
        Level::Fail
    } else if p99 >= 5.0 {
        Level::Warn
    } else {
        Level::Ok
    };
    item(
        lvl,
        "timer jitter",
        format!("wake-up delay p99 {p99:.1} ms, max {max:.1} ms (100 x 20 ms)"),
        (lvl != Level::Ok)
            .then_some("the host is busy or throttled; stop heavy jobs (updates, builds, backups) or use a less loaded device"),
    )
    .code("timer_jitter")
}

/// H1: ICMP echo to 127.0.0.1 at 10 Hz for 2 s.
async fn loopback_rtt() -> Item {
    let mut rtt = Vec::with_capacity(20);
    let mut lost = 0;
    for _ in 0..20 {
        let r = probe::icmp::ping("lo", Ipv4Addr::LOCALHOST.into(), Duration::from_millis(500)).await;
        match r.rtt_ms.filter(|_| r.ok) {
            Some(v) => rtt.push(v),
            None => lost += 1,
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    if rtt.is_empty() {
        return item(Level::Warn, "loopback rtt", "no reply from 127.0.0.1", Some("check the icmp permission line above"));
    }
    let p99 = quantile(&mut rtt, 0.99).unwrap_or(0.0);
    let bad = lost > 0 || p99 >= 2.0;
    item(
        if bad { Level::Warn } else { Level::Ok },
        "loopback rtt",
        format!("p99 {p99:.2} ms, lost {lost}/20"),
        bad.then_some("the host's own network stack is slow; RTT spikes may come from this device, not the network"),
    )
}

/// H1 / H11: share of the last 10 s in which tasks waited for CPU or disk.
fn pressure(dir: &std::path::Path) -> Option<Item> {
    let some = |name: &str| Psi::read(&dir.join(name)).and_then(|p| p.some_avg10);
    let (cpu, io) = (some("cpu"), some("io"));
    if cpu.is_none() && io.is_none() {
        return None;
    }
    let worst = cpu.unwrap_or(0.0).max(io.unwrap_or(0.0));
    let lvl = if worst >= 25.0 {
        Level::Fail
    } else if worst >= 5.0 {
        Level::Warn
    } else {
        Level::Ok
    };
    let f = |v: Option<f64>| v.map_or("-".to_string(), |v| format!("{v:.1}%"));
    Some(
        item(
            lvl,
            "cpu/io pressure",
            format!("cpu {} io {} (PSI some avg10)", f(cpu), f(io)),
            (lvl != Level::Ok)
                .then_some("tasks wait for CPU or disk; probe ticks will be late (overrun). Stop the busy job or use faster storage"),
        )
        .code("host_pressure"),
    )
}

/// H8 / B11: 5 echoes to the gateway through `iface`; the interface's own receive counter
/// must grow by at least the number of replies.
async fn path_proof(permission: &[Item], iface: &str, others: &[&str], gateway: Option<Ipv4Addr>) -> Option<Item> {
    let l = net::link(iface);
    if !(l.present && l.up && l.carrier && l.ipv4.is_some()) {
        return None;
    }
    let gw = gateway.or(l.gateway)?;
    let before = net::rx_packets(iface)?;
    let (mut ok, mut err) = (0u64, String::new());
    for _ in 0..5 {
        let r = net::ping(iface, gw.into()).await;
        ok += u64::from(r.ok);
        err = r.err.unwrap_or(err);
    }
    let delta = net::rx_packets(iface)?.saturating_sub(before);
    let name = format!("path proof {iface}");
    Some(if ok == 0 {
        match returns_elsewhere(iface, others, gw).await {
            Some((other, extra)) => {
                crossed(name, format!("0/5 replies from {gw}, and {extra} extra packet(s) arrived on {other} for {PROOF_BURST} echoes"))
            }
            // No reply shows nothing about the separation of the paths: the fault is the one of `check`.
            None => preflight_net::silent_gateway(permission, iface, name, format!("0/5 replies from {gw}"), &err),
        }
    } else if delta < ok {
        crossed(name, format!("{ok}/5 replies from {gw}, but only {delta} packet(s) received on {iface}"))
    } else {
        item(Level::Ok, name, format!("{ok}/5 replies from {gw}, {delta} packet(s) received on {iface}"), None)
    })
}

/// Replies come back on another interface.
fn crossed(name: String, detail: String) -> Item {
    let fix = "replies come back on the other interface (ARP flux / rp_filter); install deploy/90-linkwatch.conf and run `sysctl --system`";
    item(Level::Fail, name, detail, Some(fix)).code("path_isolation")
}

/// No echo through `iface` got a reply: do the replies arrive on another interface? A socket bound
/// to `iface` never gets such a reply, so only the receive counters show it. The running monitor
/// receives packets all the time: a burst of echoes must stand out above an idle window of the same
/// length. Returns the interface and the extra packets on it.
async fn returns_elsewhere(iface: &str, others: &[&str], gw: Ipv4Addr) -> Option<(String, u64)> {
    if others.is_empty() {
        return None;
    }
    let read = || others.iter().map(|n| net::rx_packets(n).unwrap_or(0)).collect::<Vec<u64>>();
    let before = read();
    let burst = futures::future::join_all((0..PROOF_BURST).map(|_| net::ping(iface, gw.into()))).await;
    let during = read();
    if burst.iter().any(|r| r.ok) {
        return None;
    }
    net::pause(Duration::from_millis(PING_TIMEOUT_MS)).await;
    let after = read();
    others.iter().enumerate().find_map(|(i, other)| {
        let extra = (during[i] - before[i]).saturating_sub(after[i] - during[i]);
        (extra >= PROOF_BURST_MIN).then(|| (other.to_string(), extra))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::fake::{FAKE_NET, FakeNet};

    #[test]
    fn quantiles() {
        let mut v = vec![5.0, 1.0, 3.0, 2.0, 4.0];
        assert_eq!(quantile(&mut v, 0.5), Some(3.0));
        assert_eq!(quantile(&mut v, 1.0), Some(5.0));
        assert_eq!(quantile(&mut [], 0.5), None);
    }

    #[tokio::test]
    async fn a_path_proof_with_no_reply_is_a_silent_gateway() {
        let gw = Ipv4Addr::new(192, 0, 2, 1);
        let fake = FakeNet::default().path("wlan9", Some(Ipv4Addr::new(192, 0, 2, 10)), Some(gw));
        let line = FAKE_NET.scope(fake, path_proof(&[], "wlan9", &[], Some(gw))).await.expect("the path has an address");
        assert_eq!((line.level, line.code), (Level::Fail, "gateway_silent"), "{}", line.detail);
    }

    /// Replies that all come back on the other interface are a fault of the path separation, not
    /// a silent router. The other interface is busy anyway while the monitor runs.
    #[tokio::test]
    async fn replies_that_all_come_back_elsewhere_are_path_isolation() {
        let gw = Ipv4Addr::new(192, 0, 2, 1);
        let two = || {
            let a = FakeNet::default().path("wlan9", Some(Ipv4Addr::new(192, 0, 2, 10)), Some(gw));
            a.path("eth9", Some(Ipv4Addr::new(192, 0, 2, 11)), Some(gw))
        };
        let ifaces = [("wlan9".to_string(), IfaceRole::Wifi), ("eth9".to_string(), IfaceRole::Ethernet)];
        // (case, network, code of the path proof of wlan9)
        let rows = [
            ("replies on eth9", two().comes_back("wlan9", gw, "eth9"), "path_isolation"),
            ("replies on a busy eth9", two().busy("eth9", 40).comes_back("wlan9", gw, "eth9"), "path_isolation"),
            ("silent router, busy eth9", two().busy("eth9", 40), "gateway_silent"),
            ("silent router, quiet eth9", two(), "gateway_silent"),
        ];
        for (case, fake, code) in rows {
            let lines = FAKE_NET.scope(fake, path_proofs(&ifaces, None)).await;
            let wlan = lines.iter().find(|i| i.name == "path proof wlan9").expect("a line for wlan9");
            assert_eq!((wlan.level, wlan.code), (Level::Fail, code), "{case}: {}", wlan.detail);
        }
    }

    #[test]
    fn pressure_levels() {
        let d = std::env::temp_dir().join(format!("lw-psi-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("cpu"), "some avg10=0.50 avg60=0 avg300=0 total=0\n").unwrap();
        std::fs::write(d.join("io"), "some avg10=30.00 avg60=0 avg300=0 total=0\n").unwrap();
        assert_eq!(pressure(&d).unwrap().level, Level::Fail);
        assert_eq!(pressure(&d).unwrap().detail, "cpu 0.5% io 30.0% (PSI some avg10)");
        std::fs::write(d.join("io"), "some avg10=1.00 avg60=0 avg300=0 total=0\n").unwrap();
        assert_eq!(pressure(&d).unwrap().level, Level::Ok);
        assert!(pressure(&d.join("missing")).is_none());
        let _ = std::fs::remove_dir_all(d);
    }
}
