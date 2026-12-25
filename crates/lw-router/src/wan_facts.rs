//! What the router says about itself next to its counters (task 0687): its outside address after each poll, and
//! one time each hour NAT, the kind of the connection, the count of port rules and the IPv6 firewall.
//!
//! The requests go out in the pause after a poll, one by one, and only while the time limit of one more request
//! fits into the pause: the next poll of the counters never waits. No text of the router leaves this module.

use super::igd_poll::Clock;
use super::limits::{FACTS_EVERY, MAX_PORT_RULES};
use super::soap::{Action, Service};
use super::{BadAnswer, HTTP_TIMEOUT, HttpUrl, IgdEndpoints, http_exchange_raw, xml_tag_text};
use lw_model::{Ipv4Scope, NoFactCause, RouterConnection, RouterFactsEvent};
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::net::Ipv4Addr;
use std::time::Duration;

/// The outside address that the router gave. It is personal data: hash it at once, and never store or log it.
/// `Debug` does not show it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct OutsideAddr(Ipv4Addr);

impl OutsideAddr {
    /// `addr`, if it can be the outside address of a home: global, shared or private. `0.0.0.0` is what a router
    /// says when its line is down.
    pub fn of(addr: Ipv4Addr) -> Option<Self> {
        match Ipv4Scope::of(addr) {
            Ipv4Scope::Global | Ipv4Scope::Shared | Ipv4Scope::Private => Some(Self(addr)),
            Ipv4Scope::ThisNetwork
            | Ipv4Scope::Loopback
            | Ipv4Scope::LinkLocal
            | Ipv4Scope::IetfProtocol
            | Ipv4Scope::Documentation
            | Ipv4Scope::Benchmarking
            | Ipv4Scope::Multicast
            | Ipv4Scope::Broadcast
            | Ipv4Scope::Reserved => None,
        }
    }

    /// The raw address, for the salted hash and the class only.
    pub fn raw(self) -> Ipv4Addr {
        self.0
    }
}

impl std::fmt::Debug for OutsideAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OutsideAddr(hidden)")
    }
}

/// What the pause after one poll gave.
#[derive(Debug, Default)]
pub struct PauseRead {
    /// The outside address, if the router gave one in this pause.
    pub outside: Option<OutsideAddr>,
    /// The full set, when it is new or not the same as the last one. `iface` is absent: the caller knows it.
    pub facts: Option<RouterFactsEvent>,
}

/// Why a request gave no usable answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    Refused,
    /// The list of rules has no entry at this place.
    EndOfList,
    NoValue,
    Silent,
}

impl From<Fault> for NoFactCause {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Refused => NoFactCause::Refused,
            Fault::EndOfList | Fault::NoValue => NoFactCause::NoValue,
            Fault::Silent => NoFactCause::NoAnswer,
        }
    }
}

/// The kind of an answer that is not a success, from its HTTP code and the UPnP error code in its body.
///
/// Refused is what stays so in a run: 401 (no such action), 402 (arguments), 602 (not implemented) and 606 (not
/// authorized), or an HTTP 4xx without a UPnP code. Another error can be of this moment only: 501 (the action
/// failed) comes from routers whose line is down.
fn fault_of(http: u16, body: &str) -> Fault {
    match xml_tag_text(body, "errorCode").and_then(|c| c.parse::<u32>().ok()) {
        Some(401 | 402 | 602 | 606) => Fault::Refused,
        // 713: the index is not in the list. 714 (no such entry) says the same.
        Some(713 | 714) => Fault::EndOfList,
        Some(_) => Fault::NoValue,
        None if (400..500).contains(&http) => Fault::Refused,
        None => Fault::NoValue,
    }
}

/// The steps of the hourly read, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Nat,
    Connection,
    Idle,
    Firewall,
    Rules,
}

/// One hourly read that is not complete yet.
struct Round {
    /// The router of this read. An answer of another one does not go into the same set.
    base: String,
    step: Step,
    facts: RouterFactsEvent,
    /// Each rule that the list gave, as a number of this run. Never the rule.
    rules: HashSet<u64>,
}

/// The reader of one run.
#[derive(Default)]
pub(crate) struct FactsReader {
    /// The names of the actions that the router refused in this run.
    refused: Vec<&'static str>,
    round: Option<Round>,
    /// The router and the end of the last whole read.
    last: Option<(String, Duration)>,
    /// The time of the last request for a rule: it bounds the load also over a change of the address.
    last_rule: Option<Duration>,
    /// The last whole set, and the one that the caller got.
    known: Option<RouterFactsEvent>,
    told: Option<RouterFactsEvent>,
    outside: Option<NoFactCause>,
    /// The last pause had no room for a step, because the outside address took it.
    behind: bool,
}

impl FactsReader {
    /// The requests of one pause of the length `pause`. `restart`: the number of the last search, or why there is none.
    pub(crate) async fn read(
        &mut self,
        eps: &IgdEndpoints,
        restart: Result<u32, NoFactCause>,
        clock: &Clock,
        pause: Duration,
    ) -> PauseRead {
        let start = clock().awake;
        let fits = || pause.saturating_sub(clock().awake.saturating_sub(start)) >= HTTP_TIMEOUT;
        let mut outside = None;
        if !self.behind && fits() {
            outside = self.outside_addr(eps).await;
        }
        self.start_if_due(eps, clock);
        self.behind = self.round.is_some() && !fits();
        while fits()
            && let Some(mut round) = self.round.take()
        {
            if self.step(&mut round, eps, clock).await {
                round.facts.no_value.outside_addr = self.outside;
                self.known = Some(round.facts);
                self.last = Some((round.base, clock().real));
            } else {
                self.round = Some(round);
            }
        }
        PauseRead { outside, facts: self.changed(restart) }
    }

    /// The whole set, if the caller does not have it. A new restart number comes with the values of the last read.
    fn changed(&mut self, restart: Result<u32, NoFactCause>) -> Option<RouterFactsEvent> {
        let known = self.known.as_mut()?;
        (known.restart_number, known.no_value.restart_number) = split(restart);
        if self.told.as_ref() == Some(known) {
            return None;
        }
        self.told = Some(known.clone());
        self.told.clone()
    }

    fn start_if_due(&mut self, eps: &IgdEndpoints, clock: &Clock) {
        let base = eps.base.base_string();
        if self.round.as_ref().is_some_and(|r| r.base != base) {
            self.round = None;
        }
        let waits = |(of, end): &(String, Duration)| *of == base && clock().real.saturating_sub(*end) < FACTS_EVERY;
        if self.round.is_none() && !self.last.as_ref().is_some_and(waits) {
            self.round = Some(Round { base, step: Step::Nat, facts: RouterFactsEvent::default(), rules: HashSet::new() });
        }
    }

    async fn outside_addr(&mut self, eps: &IgdEndpoints) -> Option<OutsideAddr> {
        let answer = self.ask(eps, eps.wan_conn.as_ref(), Action::ExternalAddress).await;
        let (addr, why) = split(answer.and_then(|xml| outside_of(&xml).ok_or(NoFactCause::NoValue)));
        self.outside = why;
        addr
    }

    /// One request of the hourly read. True: the read is complete.
    async fn step(&mut self, round: &mut Round, eps: &IgdEndpoints, clock: &Clock) -> bool {
        let line = eps.wan_conn.as_ref();
        let Round { step, facts, .. } = round;
        let why = &mut facts.no_value;
        match *step {
            Step::Nat => {
                let answer = self.ask(eps, line, Action::NatStatus).await;
                (facts.nat, why.nat) = split(answer.and_then(|xml| flag(&xml, "NewNATEnabled")));
                *step = Step::Connection;
            }
            Step::Connection => {
                let answer = self.ask(eps, line, Action::ConnectionType).await;
                let kind = answer.and_then(|xml| xml_tag_text(&xml, "NewConnectionType").ok_or(NoFactCause::NoValue));
                (facts.connection, why.connection) = split(kind.map(|text| connection_of(&text)));
                *step = Step::Idle;
            }
            Step::Idle => {
                let answer = self.ask(eps, line, Action::IdleTime).await;
                let seconds = |xml: String| xml_tag_text(&xml, "NewIdleDisconnectTime")?.parse().ok();
                (facts.idle_disconnect_s, why.idle_disconnect_s) = split(answer.and_then(|xml| seconds(xml).ok_or(NoFactCause::NoValue)));
                *step = Step::Firewall;
            }
            Step::Firewall => {
                let answer = self.ask(eps, eps.ipv6_firewall.as_ref(), Action::FirewallStatus).await;
                // These two names have no "New" in the standard.
                let value = |tag| answer.as_ref().map_err(|e| *e).and_then(|xml| flag(xml, tag));
                (facts.ipv6_firewall, why.ipv6_firewall) = split(value("FirewallEnabled"));
                (facts.ipv6_pinholes, why.ipv6_pinholes) = split(value("InboundPinholeAllowed"));
                *step = Step::Rules;
            }
            Step::Rules => return self.rule(round, eps, clock).await,
        }
        false
    }

    /// One request for a rule. True: the count is known, or it is known that there is none.
    async fn rule(&mut self, round: &mut Round, eps: &IgdEndpoints, clock: &Clock) -> bool {
        let Round { facts, rules, .. } = round;
        let now = clock().real;
        if rules.is_empty() && self.last_rule.is_some_and(|last| now.saturating_sub(last) < FACTS_EVERY) {
            facts.no_value.port_rules = Some(NoFactCause::NotAsked);
            return true;
        }
        let asked = rules.len() as u32;
        let counted = match self.ask_rule(eps, asked).await {
            Ok(Some(xml)) => match rule_id(&xml) {
                // The same rule again: this router does not look at the index, or its list moved during the read.
                Some(id) if !rules.insert(id) => Err(NoFactCause::NoValue),
                Some(_) if asked + 1 < MAX_PORT_RULES => {
                    self.last_rule = Some(now);
                    return false;
                }
                Some(_) => Ok(MAX_PORT_RULES),
                None => Err(NoFactCause::NoValue),
            },
            Ok(None) => Ok(asked),
            Err(why) => Err(why),
        };
        self.last_rule = Some(now);
        (facts.port_rules, facts.no_value.port_rules) = split(counted);
        facts.port_rules_at_least = counted == Ok(MAX_PORT_RULES);
        true
    }

    /// The rule at `index`; None is the end of the list.
    async fn ask_rule(&mut self, eps: &IgdEndpoints, index: u32) -> Result<Option<String>, NoFactCause> {
        let action = Action::PortRule(index);
        match self.request(eps, eps.wan_conn.as_ref(), action).await? {
            Ok(xml) => Ok(Some(xml)),
            Err(Fault::EndOfList) => Ok(None),
            Err(fault) => Err(fault.into()),
        }
    }

    async fn ask(&mut self, eps: &IgdEndpoints, service: Option<&Service>, action: Action) -> Result<String, NoFactCause> {
        self.request(eps, service, action).await?.map_err(NoFactCause::from)
    }

    /// Sends one request, if the router has the service and did not refuse the action in this run.
    async fn request(
        &mut self,
        eps: &IgdEndpoints,
        service: Option<&Service>,
        action: Action,
    ) -> Result<Result<String, Fault>, NoFactCause> {
        let service = service.ok_or(NoFactCause::NotOffered)?;
        if self.refused.contains(&action.name()) {
            return Err(NoFactCause::Refused);
        }
        let answer = exchange(&eps.base, service, action).await;
        if answer == Err(Fault::Refused) {
            self.refused.push(action.name());
        }
        Ok(answer)
    }
}

/// One request with the size and time limits of the counter poll. The error of a request is a class: its text can
/// hold an address.
async fn exchange(base: &HttpUrl, service: &Service, action: Action) -> Result<String, Fault> {
    let (target, request) = action.request(base, service);
    match http_exchange_raw(&target, request.as_bytes(), HTTP_TIMEOUT).await {
        Ok((code, _, body)) if (200..300).contains(&code) => Ok(body),
        Ok((code, _, body)) => Err(fault_of(code, &body)),
        Err(e) if e.is::<BadAnswer>() => Err(Fault::NoValue),
        Err(_) => Err(Fault::Silent),
    }
}

fn split<T>(value: Result<T, NoFactCause>) -> (Option<T>, Option<NoFactCause>) {
    match value {
        Ok(value) => (Some(value), None),
        Err(why) => (None, Some(why)),
    }
}

fn outside_of(xml: &str) -> Option<OutsideAddr> {
    OutsideAddr::of(xml_tag_text(xml, "NewExternalIPAddress")?.parse().ok()?)
}

/// A UPnP boolean: the standard permits these six words.
fn flag(xml: &str, tag: &str) -> Result<bool, NoFactCause> {
    match xml_tag_text(xml, tag).map(|text| text.to_ascii_lowercase()).as_deref() {
        Some("1" | "true" | "yes") => Ok(true),
        Some("0" | "false" | "no") => Ok(false),
        _ => Err(NoFactCause::NoValue),
    }
}

fn connection_of(text: &str) -> RouterConnection {
    match text.to_ascii_lowercase().as_str() {
        "unconfigured" => RouterConnection::Unconfigured,
        "ip_routed" => RouterConnection::Routed,
        "ip_bridged" => RouterConnection::Bridged,
        "dhcp_spoofed" => RouterConnection::DhcpSpoofed,
        "pppoe_bridged" => RouterConnection::PppoeBridged,
        "pptp_relay" | "l2tp_relay" | "pppoe_relay" => RouterConnection::Relay,
        _ => RouterConnection::Other,
    }
}

/// A number for the rule in an answer: the outside port, the protocol and the remote host name one rule. None: the
/// answer has no rule.
fn rule_id(xml: &str) -> Option<u64> {
    let port = xml_tag_text(xml, "NewExternalPort")?;
    let mut hasher = DefaultHasher::new();
    (port, xml_tag_text(xml, "NewProtocol"), xml_tag_text(xml, "NewRemoteHost")).hash(&mut hasher);
    Some(hasher.finish())
}

#[cfg(test)]
#[path = "wan_facts_tests.rs"]
mod tests;
