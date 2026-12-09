//! The DNS query of one slot per path (task 0224): which server and class it asks, and what the
//! sample records of it. One query per path per slot, as before task 0224.

use super::*;
use lw_sense::probe::dns::DnsReply;
use lw_sense::probe::dns_set::{Pick, ResolverSet, RouterDns};

/// The DNS round of the tick `tick` (0, 1, 2, ...), `None` when the tick has no DNS query (one
/// every `dns_every` ticks).
pub(super) fn round_of_tick(tick: u64, dns_every: u64) -> Option<u64> {
    let every = dns_every.max(1);
    tick.is_multiple_of(every).then_some(tick / every)
}

/// The DNS round of a tick with the resolver set of all paths, read on DNS ticks only.
pub(super) struct DnsRound {
    round: u64,
    set: ResolverSet,
}

impl DnsRound {
    pub(super) fn of_tick(ctx: &Ctx, tick: u64, dns_every: u64) -> Option<Self> {
        let round = round_of_tick(tick, dns_every)?;
        let set = resolvers::for_paths(ctx.ifaces.get().iter().map(|(n, _)| n.as_str()), &ctx.cfg.targets.public_dns());
        Some(Self { round, set })
    }

    /// The query of a path with the gateway `gw`: the server of this round, and whether that
    /// server is a gateway still on trial (`RouterDns::confirmed`).
    pub(super) fn ask(&self, gw: Option<Ipv4Addr>, routers: &RouterDns) -> Option<DnsAsk> {
        let pick = self.set.pick(routers.router_of(gw, &self.set), self.round)?;
        let trial = pick.class == DnsClass::Router && !routers.confirmed(pick.server, &self.set);
        Some(DnsAsk { pick, trial })
    }
}

/// The DNS query of one path in a slot.
#[derive(Clone, Copy, Debug)]
pub(super) struct DnsAsk {
    pub(super) pick: Pick,
    /// The server is a gateway on trial: a lost query is no evidence.
    pub(super) trial: bool,
}

/// A query to the gateway, for [`RouterDns::note`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RouterTry {
    pub(super) gw: Ipv4Addr,
    pub(super) answer: Option<DnsAnswer>,
    pub(super) gw_answered: bool,
}

/// Writes the DNS query `ask` and its reply into the sample `s` (its gateway result is set).
/// A gateway on trial that did not reply is not recorded: it may have no DNS listener, which must
/// not look like a DNS failure. Returns the router try, if the query asked the gateway.
pub(super) fn record(s: &mut Sample, ask: DnsAsk, reply: &DnsReply) -> Option<RouterTry> {
    let gw_answered = s.gw.as_ref().is_some_and(|g| g.ok);
    let tried = (ask.pick.class == DnsClass::Router).then_some(RouterTry { gw: ask.pick.server, answer: reply.answer, gw_answered });
    let replied = reply.answer.is_some_and(|a| a != DnsAnswer::Timeout);
    if ask.trial && !replied {
        return tried;
    }
    s.dns = Some(reply.result.clone().from_server(ask.pick.server));
    s.dns_class = Some(ask.pick.class);
    s.dns_answer = reply.answer;
    s.dns_used = Some(ask.pick.used);
    tried
}

/// Notes the router tries of one tick: one try per gateway (review r1 f8). The paths on one
/// gateway ask it in the same second; a reply on any path confirms it, and the try counts while
/// the gateway answered ICMP on any path.
pub(super) fn note_tries(routers: &mut RouterDns, tries: impl IntoIterator<Item = RouterTry>) {
    let mut by_gw: Vec<RouterTry> = Vec::new();
    for t in tries {
        let replied = |a: Option<DnsAnswer>| a.is_some_and(|a| a != DnsAnswer::Timeout);
        match by_gw.iter_mut().find(|m| m.gw == t.gw) {
            Some(m) => {
                if !replied(m.answer) {
                    m.answer = t.answer.or(m.answer);
                }
                m.gw_answered |= t.gw_answered;
            }
            None => by_gw.push(t),
        }
    }
    for t in by_gw {
        routers.note(t.gw, t.answer, t.gw_answered);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0303: a DNS query every 3 ticks; between them, none. The round counts the queries.
    #[test]
    fn a_dns_tick_has_the_next_round_and_other_ticks_have_none() {
        let got: Vec<_> = (0..7).map(|t| round_of_tick(t, 3)).collect();
        assert_eq!(got, [Some(0), None, None, Some(1), None, None, Some(2)]);
    }

    fn sample(gw_ok: bool) -> Sample {
        let mut s = super::super::probed_tests::empty_sample();
        s.gw = Some(if gw_ok { ProbeResult::ok(2.0) } else { ProbeResult::fail("timeout") });
        s
    }

    fn reply(answer: Option<DnsAnswer>) -> DnsReply {
        let ok = answer.is_some_and(DnsAnswer::is_answer);
        let result = if ok { ProbeResult::ok(9.0) } else { ProbeResult::fail("timeout") };
        DnsReply { result, answer, a: Vec::new() }
    }

    /// Rows: (case, class, on trial, answer, gateway answered ICMP, recorded class, router try).
    #[test]
    fn a_lost_try_of_a_gateway_on_trial_is_not_recorded() {
        use DnsAnswer::{Servfail, Timeout};
        let gw = Ipv4Addr::new(192, 0, 2, 1);
        let rows = [
            ("trial, timeout", DnsClass::Router, true, Some(Timeout), true, None, true),
            ("trial, no reply at all", DnsClass::Router, true, None, true, None, true),
            ("trial, SERVFAIL is a reply", DnsClass::Router, true, Some(Servfail), true, Some(DnsClass::Router), true),
            ("confirmed router hangs (s2)", DnsClass::Router, false, Some(Timeout), true, Some(DnsClass::Router), true),
            ("public server", DnsClass::Public, false, Some(Timeout), false, Some(DnsClass::Public), false),
        ];
        for (name, class, trial, answer, gw_ok, recorded, router_try) in rows {
            let mut s = sample(gw_ok);
            let ask = DnsAsk { pick: Pick { class, server: gw, used: true }, trial };
            let tried = record(&mut s, ask, &reply(answer));
            assert_eq!(s.dns_class, recorded, "{name}");
            assert_eq!(s.dns.is_some(), recorded.is_some(), "{name}");
            assert_eq!(s.dns_used, recorded.map(|_| true), "{name}");
            assert_eq!(tried, router_try.then_some(RouterTry { gw, answer, gw_answered: gw_ok }), "{name}");
        }
    }

    /// Review r1 f8: two paths on one gateway in one router round are one try. Three rounds
    /// without a reply remove the router class; one reply on any path confirms it.
    #[test]
    fn two_paths_on_one_gateway_are_one_router_try() {
        let gw = Ipv4Addr::new(192, 0, 2, 1);
        let lost = |gw_answered| RouterTry { gw, answer: None, gw_answered };
        let set = ResolverSet::new(vec![], vec![Ipv4Addr::new(192, 0, 2, 20)]);
        let mut routers = RouterDns::default();
        for round in 0..lw_sense::probe::dns_set::ROUTER_DNS_TRIES {
            assert_eq!(routers.router_of(Some(gw), &set), Some(gw), "round {round}: still on trial");
            note_tries(&mut routers, [lost(true), lost(true)]);
        }
        assert_eq!(routers.router_of(Some(gw), &set), None, "three rounds without a reply");
        let mut routers = RouterDns::default();
        note_tries(&mut routers, [lost(true), RouterTry { answer: Some(DnsAnswer::Refused), ..lost(false) }]);
        assert!(routers.confirmed(gw, &set), "a reply on one path confirms the gateway");
    }
}
