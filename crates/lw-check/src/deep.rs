//! `linkwatch check --deep`: about 10 s of active self-tests on top of `check`
//! (docs/HOST-ISOLATION-SCENARIOS.md section 3.1).
//!
//! 1. Timer wake-up jitter of this host (H1): the scheduler must wake the probe loop on time.
//! 2. Loopback ICMP RTT (H1): the host's own network stack must answer in well under 2 ms.
//! 3. CPU / IO pressure (Linux PSI, H1, H11).
//! 4. Path proof per interface (H8, B11): echo replies to the gateway must arrive on the
//!    interface that sent the request, not on the other one.

use super::{Level, Line, item, net, preflight_net};
use crate::text::net as t;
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

pub async fn deep(ifaces: &[(String, IfaceRole)], gateway: Option<IpAddr>) -> Vec<Line> {
    let gateway = gateway.and_then(as_v4);
    let mut out = vec![timer_jitter().await, loopback_rtt().await];
    out.extend(pressure(std::path::Path::new("/proc/pressure")));
    // Only read: `check` prints the line itself. The path proof needs it to code a silent gateway.
    let mut permission = Vec::new();
    preflight_net::icmp_permission(&mut permission);
    for (name, _) in ifaces {
        out.extend(path_proof(&permission, name, gateway).await);
    }
    out
}

/// H1: 100 sleeps of 20 ms; how late does the host wake us?
async fn timer_jitter() -> Line {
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
    let detail = t::JITTER_DETAIL.arg("p99", format!("{p99:.1}")).arg("max", format!("{max:.1}"));
    item(lvl, t::JITTER_NAME.p(), detail, (lvl != Level::Ok).then(|| t::JITTER_FIX.p())).code("timer_jitter")
}

/// H1: ICMP echo to 127.0.0.1 at 10 Hz for 2 s.
async fn loopback_rtt() -> Line {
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
        return item(Level::Warn, t::LOOPBACK_NAME.p(), t::LOOPBACK_NONE.p(), Some(t::LOOPBACK_NONE_FIX.p()));
    }
    let p99 = quantile(&mut rtt, 0.99).unwrap_or(0.0);
    let bad = lost > 0 || p99 >= 2.0;
    let detail = t::LOOPBACK_DETAIL.arg("p99", format!("{p99:.2}")).arg("lost", lost);
    item(if bad { Level::Warn } else { Level::Ok }, t::LOOPBACK_NAME.p(), detail, bad.then(|| t::LOOPBACK_FIX.p()))
}

/// H1 / H11: share of the last 10 s in which tasks waited for CPU or disk.
fn pressure(dir: &std::path::Path) -> Option<Line> {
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
    let detail = t::PRESSURE_DETAIL.arg("cpu", f(cpu)).arg("io", f(io));
    Some(item(lvl, t::PRESSURE_NAME.p(), detail, (lvl != Level::Ok).then(|| t::PRESSURE_FIX.p())).code("host_pressure"))
}

/// H8 / B11: 5 echoes to the gateway through `iface`; the interface's own receive counter
/// must grow by at least the number of replies.
async fn path_proof(permission: &[Line], iface: &str, gateway: Option<Ipv4Addr>) -> Option<Line> {
    // A link that was not read proves nothing: no line, as for a path without link.
    let l = net::link(iface).filter(|l| l.present && l.up && l.carrier && l.ipv4.is_some())?;
    let gw = gateway.or(l.gateway)?;
    let before = net::rx_packets(iface)?;
    let (mut ok, mut err) = (0u64, String::new());
    for _ in 0..5 {
        let r = net::ping(iface, gw.into()).await;
        ok += u64::from(r.ok);
        err = r.err.unwrap_or(err);
    }
    let delta = net::rx_packets(iface)?.saturating_sub(before);
    let name = t::PROOF_NAME.arg("iface", iface);
    Some(if ok == 0 {
        // No reply shows nothing about the separation of the paths: the fault is the one of `check`.
        preflight_net::silent_gateway(permission, iface, name, t::PROOF_NONE.arg("gw", gw), &err)
    } else if delta < ok {
        let detail = t::PROOF_LEAK.arg("ok", ok).arg("gw", gw).arg("delta", delta).arg("iface", iface);
        item(Level::Fail, name, detail, Some(t::PROOF_LEAK_FIX.p())).code("path_isolation")
    } else {
        item(Level::Ok, name, t::PROOF_OK.arg("ok", ok).arg("gw", gw).arg("delta", delta).arg("iface", iface), None)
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
        let line = FAKE_NET.scope(fake, path_proof(&[], "wlan9", Some(gw))).await.expect("the path has an address");
        assert_eq!((line.level, line.code), (Level::Fail, "gateway_silent"), "{}", line.detail);
        // Task 0479: a `--deep` line in each language, with its count and its interface.
        assert_eq!((line.name.as_str(), line.detail.as_str()), ("path proof wlan9", "0/5 replies from 192.0.2.1"));
        let uk = line.localized(crate::Lang::Uk);
        assert_eq!((uk.name.as_str(), uk.detail.as_str()), ("перевірка шляху wlan9", "0/5 відповідей від 192.0.2.1"));
        assert_eq!(uk.fix.as_deref(), Some("якщо помилка 'permission', див. рядок «дозвіл ICMP»; інакше роутер не відповідає на wlan9"));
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
