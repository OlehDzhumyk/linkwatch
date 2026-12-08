//! The class of a DNS server and the class of its answer (task 0224): which resolver a path asked
//! and what came back. Optional fields of a [`crate::Sample`]: sessions before task 0224 have none.

use serde::{Deserialize, Serialize};

/// Who runs the DNS server that a path asked. The probe decides it from the resolver set
/// (`lw_sense::probe::dns_set`); the analyzer reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DnsClass {
    /// The gateway of the path, when it answers on port 53 (its DNS relay).
    Router,
    /// A server of the DHCP lease or of the upstream `resolv.conf` that is not the gateway.
    Provider,
    /// A public server: `[targets] dns_servers`, else the defaults of the config.
    Public,
}

impl DnsClass {
    pub const ALL: [DnsClass; 3] = [DnsClass::Router, DnsClass::Provider, DnsClass::Public];
}

/// What one DNS query got back, from the reply parser. NOERROR and NXDOMAIN are both answers
/// (`ProbeResult::ok`); the other values are failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DnsAnswer {
    Ok,
    Nxdomain,
    Servfail,
    Refused,
    /// No reply before the probe timeout.
    Timeout,
    /// A reply with another error code (FORMERR, NOTIMP, ...).
    BadReply,
}

impl DnsAnswer {
    /// The server answered the question (NOERROR or NXDOMAIN): the query is `ok`.
    pub fn is_answer(self) -> bool {
        matches!(self, Self::Ok | Self::Nxdomain)
    }
}

/// Answers and failures of one class of DNS server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ClassTally {
    pub ok: u32,
    pub fail: u32,
}

impl ClassTally {
    /// No query of this class: the class is unknown, never good.
    pub fn is_empty(self) -> bool {
        self.ok + self.fail == 0
    }
}

/// The DNS queries of an incident by server class (task 0224). The support pack quotes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DnsClassCounts {
    pub router: ClassTally,
    pub provider: ClassTally,
    pub public: ClassTally,
}

impl DnsClassCounts {
    /// Counts one query of `class`: an answer when `ok`.
    pub fn add(&mut self, class: DnsClass, ok: bool) {
        let t = self.tally_mut(class);
        if ok {
            t.ok += 1;
        } else {
            t.fail += 1;
        }
    }

    /// The tally of `class`.
    pub fn of(&self, class: DnsClass) -> ClassTally {
        match class {
            DnsClass::Router => self.router,
            DnsClass::Provider => self.provider,
            DnsClass::Public => self.public,
        }
    }

    /// Adds the counts of `other`.
    pub fn merge(&mut self, other: &DnsClassCounts) {
        for c in DnsClass::ALL {
            let o = other.of(c);
            let t = self.tally_mut(c);
            t.ok += o.ok;
            t.fail += o.fail;
        }
    }

    /// No classed query at all (a session before task 0224).
    pub fn is_empty(&self) -> bool {
        DnsClass::ALL.iter().all(|c| self.of(*c).is_empty())
    }

    fn tally_mut(&mut self, class: DnsClass) -> &mut ClassTally {
        match class {
            DnsClass::Router => &mut self.router,
            DnsClass::Provider => &mut self.provider,
            DnsClass::Public => &mut self.public,
        }
    }
}
