//! The IPv6 round of one path in one tick (task 0462, ADR 0012 addendum): collect only. No verdict,
//! episode or incident reads what it records.

use super::*;
use lw_sense::probe::v6::{self, Ipv6Mode, Net6, Plan6, Round6};
use std::future::Future;
use std::net::Ipv6Addr;

/// Public IPv6 resolvers for `dns6` when the host has no IPv6 server of its own: the default IPv6
/// internet targets are the anycast addresses of public resolvers.
const PUBLIC_DNS6: [Ipv6Addr; 3] = config::DEFAULT_INTERNET6;

/// What the IPv6 part of a path does in this tick.
#[derive(Debug)]
pub(super) enum Want6<'a> {
    /// Not measured: `ipv6 = "off"`, the link is down or nobody read it (its IPv6 addresses are not
    /// known then), or the host's own address failed DAD (ADR 0012 rules 3, 5, 7). Every IPv6 field is
    /// absent.
    NotMeasured,
    /// Measured, no IPv6 here: no usable global address or no IPv6 default route. No probe.
    NoIp,
    /// Probe; the class of the AAAA resolver of the plan, if it has one.
    Probe(Plan6<'a>, Option<Dns6Class>),
}

/// The IPv6 part of the path with the link state `link` in a tick with the plan `plan`; `dns6`:
/// the resolver of its AAAA query and its class.
pub(super) fn want<'a>(t: &'a config::Targets, link: Option<&LinkState>, plan: TickPlan, dns6: Option<(Ipv6Addr, Dns6Class)>) -> Want6<'a> {
    let Some(link) = link else { return Want6::NotMeasured };
    let up = link.present && link.up && link.carrier;
    if t.ipv6 == Ipv6Mode::Off || !up || link.v6.ipv6_dad_failed {
        return Want6::NotMeasured;
    }
    let (Some(_), Some(gateway6)) = (link.v6.ipv6, link.v6.gateway6) else { return Want6::NoIp };
    let plan6 = Plan6 {
        has_global: true,
        gateway6: Some(gateway6),
        internet6: &t.internet6,
        tcp6: if plan.do_tcp { &t.tcp6 } else { &[] },
        dns6: dns6.map(|d| d.0),
        dns_name: &t.dns_name,
        timeout: plan.timeout,
    };
    Want6::Probe(plan6, dns6.map(|d| d.1))
}

/// The IPv6 round of `want`; `None` when it sends nothing.
pub(super) async fn round<N: Net6>(net: &N, iface: &str, want: &Want6<'_>) -> Option<Round6> {
    let Want6::Probe(plan, _) = want else { return None };
    v6::round(net, Ipv6Mode::Auto, iface, plan).await
}

/// Runs the IPv4 probes `v4` and the IPv6 round `v6` of one path side by side. The IPv6 round gets
/// at most `limit` (`probe::v6::round_limit` of the probe timeout); over it, it is "not measured"
/// (ADR 0012 rule 5). So a stalled IPv6 probe never holds the IPv4 sample longer than that.
pub(super) async fn beside_v4<A>(
    v4: impl Future<Output = A>,
    v6: impl Future<Output = Option<Round6>>,
    limit: Duration,
) -> (A, Option<Round6>) {
    tokio::join!(v4, async { tokio::time::timeout(limit, v6).await.ok().flatten() })
}

/// The IPv6 fields of a sample from `want` and the answers `round`. A probe with a local error
/// never left the host (ADR 0012 rule 7): it is left out, and a round of local errors only is
/// "not measured".
pub(super) fn sample6(want: &Want6<'_>, round: Option<Round6>) -> Sample6 {
    match (want, round) {
        (Want6::NoIp, _) => Sample6 { state6: Some(PathState::NoIp), ..Sample6::default() },
        (Want6::Probe(_, class), Some(r)) if !r.all_local() => answered(r, *class),
        _ => Sample6::default(),
    }
}

fn answered(r: Round6, class: Option<Dns6Class>) -> Sample6 {
    let left_host = |p: &ProbeResult| !v6::failed_locally(p);
    let some_multi = |rs: Vec<ProbeResult>| {
        let rs: Vec<ProbeResult> = rs.into_iter().filter(left_host).collect();
        (!rs.is_empty()).then(|| multi(&rs))
    };
    let mut s = Sample6 {
        gw6: r.gw6.filter(left_host),
        net6: some_multi(r.net6),
        tcp6: some_multi(r.tcp6),
        // The server is not stored: `ProbeResult.server` is `Ipv4Addr` (ADR 0012 rule 2).
        dns6: r.dns6.map(|d| d.result).filter(left_host),
        dns6_class: None,
        state6: None,
    };
    s.dns6_class = s.dns6.as_ref().and(class);
    s.state6 = state6(&s);
    s
}

/// ADR 0012 rule 3: the IPv6 state from the measured fields. A gateway that does not answer
/// while the internet answers is `ok` (it filters ICMPv6 echo). No internet result: not judged.
fn state6(s: &Sample6) -> Option<PathState> {
    let answered = |m: &Option<MultiResult>| m.as_ref().map(|m| m.ok > 0);
    let internet = match (answered(&s.net6), answered(&s.tcp6)) {
        (None, None) => return None,
        (a, b) => a == Some(true) || b == Some(true),
    };
    // A gateway that was not measured (`None`: a local error left it out) names no layer: only a
    // gateway that was asked and lost is `lan_down` (task 0541).
    Some(match (internet, s.gw6.as_ref().map(|g| g.ok), s.dns6.as_ref().map(|d| d.ok)) {
        (true, _, Some(false)) => PathState::DnsDown,
        (true, _, _) => PathState::Ok,
        (false, Some(false), _) => PathState::LanDown,
        (false, _, _) => PathState::WanDown,
    })
}

/// The DNS round of the AAAA query of this tick, `None` when the tick has no DNS query or IPv6 is
/// off (no resolver file is read then).
pub(super) fn dns6_round(ctx: &Ctx, tick: u64, dns_every: u64) -> Option<u64> {
    if ctx.cfg.targets.ipv6 == Ipv6Mode::Off {
        return None;
    }
    dns_slot::round_of_tick(tick, dns_every)
}

/// The resolver of the AAAA query of the path `iface` in the round `round`, and its class: a
/// server of its own link or a global one (review 0462 r1 f1), else a public one, in turn by round.
pub(super) fn dns6_of_path(iface: &str, round: Option<u64>) -> Option<(Ipv6Addr, Dns6Class)> {
    pick_dns6(lw_sense::resolvers6::v6_for_path(iface), round?)
}

fn pick_dns6(host: Vec<Ipv6Addr>, round: u64) -> Option<(Ipv6Addr, Dns6Class)> {
    let (list, class) = if host.is_empty() { (PUBLIC_DNS6.to_vec(), Dns6Class::Public) } else { (host, Dns6Class::Host) };
    list.get((round % list.len() as u64) as usize).map(|a| (*a, class))
}

#[cfg(test)]
#[path = "ipv6_tests.rs"]
mod tests;

#[cfg(test)]
mod state6_tests {
    use super::*;

    /// Task 0541 (audit f12): with the IPv6 internet lost, a gateway that was not measured (a local
    /// error left it out) names no layer: `wan_down`, not `lan_down`. A gateway that answered is
    /// `wan_down`; a gateway that was asked and lost stays `lan_down`.
    #[test]
    fn an_unmeasured_ipv6_gateway_is_not_lan_down() {
        let lost = Some(MultiResult { ok: 0, of: 3, rtt_ms: None, host_ms: None });
        // (case, gw6, expected state6)
        let rows = [
            ("gw6 not measured", None, PathState::WanDown),
            ("gw6 answered", Some(ProbeResult::ok(2.0)), PathState::WanDown),
            ("gw6 asked and lost", Some(ProbeResult::fail("timeout")), PathState::LanDown),
        ];
        for (case, gw6, want) in rows {
            let s = Sample6 { gw6, net6: lost.clone(), ..Sample6::default() };
            assert_eq!(state6(&s), Some(want), "{case}");
        }
    }
}
