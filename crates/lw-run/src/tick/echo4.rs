//! The IPv4 probes of one path in one tick, and their echo socket. [`Kernel`](lw_sense::probe::v6::Kernel) sends real
//! ICMP; a test gives a fake, so a test on a host without ping permission (the CI container) still sees the answers it
//! wants (task 0500). IPv6 has its own seam: [`lw_sense::probe::v6::Net6`]. The run uses [`TickNet`].

use super::*;
use crate::model::EchoKind;
use lw_sense::probe::late::{EchoAt, Hops};
use std::future::Future;
use std::net::IpAddr;

/// The IPv4 echo of one probe.
pub(crate) trait Echo4: Sync {
    /// One ICMP echo to `dst` through `iface`.
    fn echo4(&self, iface: &str, dst: IpAddr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send;

    /// As [`Self::echo4`], for the probe `at` of the tick (task 0668). A net that keeps no detail needs no own one.
    fn echo4_at(&self, iface: &str, dst: IpAddr, timeout: Duration, _at: EchoAt) -> impl Future<Output = ProbeResult> + Send {
        self.echo4(iface, dst, timeout)
    }

    /// A tick starts at the wall time `at`, which is `t` of its samples.
    fn start_of_tick(&self, _at: chrono::DateTime<chrono::Utc>) {}

    /// Says what the echoes gave beside their results. Called one time after the probes of a tick. Does not wait.
    fn end_of_tick(&self, _ctx: &Ctx) {}

    /// Says what is left when the tick loop stops. Does not wait.
    fn end_of_run(&self, _ctx: &Ctx) {}
}

impl Echo4 for probe::v6::Kernel {
    fn echo4(&self, iface: &str, dst: IpAddr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        probe::icmp::ping(iface, dst, timeout)
    }
}

/// The IPv4 probes of one path.
pub(super) async fn probe_v4<N: Echo4>(net: &N, cfg: Arc<Config>, plan: TickPlan, it: IfaceTick) -> Probed {
    let TickPlan { isp, do_tcp, timeout, .. } = plan;
    let IfaceTick { iface, role, link, traffic, dns, .. } = it;
    let t = &cfg.targets;
    // An unread link can be fine, so the probes go out: their answers are all that the tick knows.
    let usable = link.as_ref().is_none_or(|l| l.present && l.up && l.carrier && l.ipv4.is_some());
    let gw_target = t.gateway.or(link.as_ref().and_then(|l| l.gateway).map(Into::into));
    let [rx_delta, tx_delta] = traffic.stored_bytes();
    let s = Sample {
        v6: Default::default(),
        iface: iface.clone(),
        role,
        link,
        gw: None,
        isp: None,
        // No probe sent yet: `of` counts what was sent ([`probed`]), so a path without link
        // stores "not measured" (0 of 0), not loss (task 0541).
        net: MultiResult { ok: 0, of: 0, rtt_ms: None, host_ms: None },
        tcp: None,
        dns: None,
        rx_delta,
        tx_delta,
        state: PathState::Unknown,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: None,
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: traffic.packets,
    };
    if !usable {
        return Probed { s, dns_ans: None, slowest_rtt_ms: None, router_try: None };
    }
    let hops = Hops { gateway: gw_target, isp_hop: isp.map(Into::into) };
    let gw_f = async {
        match gw_target {
            Some(g) => Some(net.echo4_at(&iface, g, timeout, EchoAt::new(EchoKind::Gw, 0, hops)).await),
            None => None,
        }
    };
    let isp_f = async {
        match isp {
            Some(h) => Some(net.echo4_at(&iface, h.into(), timeout, EchoAt::new(EchoKind::Isp, 0, hops)).await),
            None => None,
        }
    };
    let net_f = futures::future::join_all(
        t.internet.iter().enumerate().map(|(n, ip)| net.echo4_at(&iface, *ip, timeout, EchoAt::new(EchoKind::Internet, n, hops))),
    );
    let tcp_f = async {
        if do_tcp && !t.tcp.is_empty() {
            Some(futures::future::join_all(t.tcp.iter().map(|a| probe::tcp::connect(&iface, *a, timeout))).await)
        } else {
            None
        }
    };
    let dns_f = async {
        let ask = dns?;
        Some((ask, probe::dns::query_with_answers(&iface, ask.pick.server.into(), &t.dns_name, timeout).await))
    };
    let (gw, isp, net, tcp, dns) = tokio::join!(gw_f, isp_f, net_f, tcp_f, dns_f);
    probed(s, Answers { gw, isp, net, tcp, dns })
}
