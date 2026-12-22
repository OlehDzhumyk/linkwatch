//! Incident attribution ("detective"): decides how much of an outage the measuring host itself
//! explains, with an explicit evidence list. Design and scenarios A1–A34:
//! docs/INCIDENT-ATTRIBUTION.md.
//!
//! A host effect explains an incident only when it can produce this symptom on this path
//! (scope), is strong enough for this duration (dose), came first (timing), and nothing
//! independent contradicts it (counter-evidence). Pure function, no I/O.

use super::Msg;
use super::limits::tick_floor;
use serde::{Deserialize, Serialize};

mod blinding;
mod busy;
mod candidates;
mod facts;
mod grade;
mod limits;
mod network;

pub use busy::{is_busy_air, names_raised_channel};
pub use facts::{DnsFacts, DriverReset, IncidentFacts, OtherFailure, OwnTicks};

/// Graded result of one incident.
///
/// The default is `Inconclusive` (fail closed): an episode that no stage attributed is never
/// counted as network-caused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Attribution {
    /// No host effect applies.
    Network,
    /// Host effects were present but cannot explain this outage (scope, dose or timing).
    NetworkDespiteHost,
    /// The host explains a part; the rest is the network. Not the layer verdict
    /// `Verdict::Mixed` (paths that fail at different layers). Stored data and old reports call
    /// it `mixed`, so that name is still read.
    #[serde(alias = "mixed")]
    HostAndNetwork,
    /// A weak host effect covers the outage and nothing contradicts it.
    ObserverLikely,
    /// A strong or certain host effect covers the outage and nothing contradicts it.
    ObserverConfirmed,
    /// A condition blinds the element the verdict would blame (router or line) and no
    /// independent path or log sees past it (section 10, M1/M3). Not a network incident: it is
    /// counted in `Report::inconclusive_incidents`. Also the value of an episode that no stage
    /// attributed.
    #[default]
    Inconclusive,
}

impl Attribution {
    pub fn is_observer(self) -> bool {
        matches!(self, Self::ObserverLikely | Self::ObserverConfirmed)
    }

    /// True when the attribution keeps the incident as network-caused, so its layer verdict may
    /// set the headline (`verdict::headline`). `Inconclusive` is not: the analyzer could not judge
    /// the element that the layer verdict blames.
    pub fn is_network_caused(self) -> bool {
        matches!(self, Self::Network | Self::NetworkDespiteHost | Self::HostAndNetwork)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    #[default]
    Low,
    Medium,
    High,
}

/// Host effects the detective knows (section 4 of the design).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Suspect {
    Scan,
    SpeedTest,
    SelfTraffic,
    Overrun,
    Suspend,
    DriverReset,
    Throttling,
    LowMemory,
    PowerSave,
    /// The wall clock was stepped: tick timing around it is not trustworthy.
    ClockJump,
}

/// What in the network most likely caused an incident (hints; several can apply).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NetworkCause {
    /// The router's uptime went back: it rebooted.
    RouterReboot,
    /// The router reported its WAN (line) down.
    RouterWanDown,
    /// An imported router (DOCSIS) log line at this time.
    RouterLog,
    /// The access point disconnected the client (or the association timed out).
    ApDisconnect,
    /// The Wi-Fi channel changed (DFS radar or the AP moved channel).
    ChannelSwitch,
    /// Carrier was lost on this wired path (cable, port or NIC).
    CarrierLoss,
    /// The client roamed to another access point.
    Roam,
    /// The path had a link but no address (DHCP).
    Dhcp,
    /// Weak Wi-Fi signal around the incident.
    WeakSignal,
    /// The Wi-Fi channel was very busy around the incident.
    BusyChannel,
    /// The router's DNS relay failed while a provider or public server answered (task 0224).
    DnsRouter,
    /// The provider's DNS servers failed while a public server answered (task 0224).
    DnsProvider,
    /// Every DNS server class failed while the internet answered ICMP and TCP: port 53 blocked
    /// or intercepted (task 0224).
    DnsAll,
}

/// A network element a masking condition can hide from this incident (section 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Element {
    /// The home router (everything behind the Wi-Fi access point).
    Router,
    /// The internet line (modem, cable, DSL).
    Line,
    /// Latency figures: stall counts, bufferbloat, RTT medians (session level).
    Latency,
    /// The internet provider as a whole, for example its evening congestion (session level).
    Isp,
    /// Anything that depends on the time inside a stretch nobody measured (session level; per
    /// episode: the start of an episode cut by a monitor gap, ADR 0011).
    Timing,
    /// Every network result of the session (session level).
    Network,
}

/// The condition that hides an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum BlindCause {
    /// The Wi-Fi channel was very busy.
    BusyChannel,
    /// The Wi-Fi signal was weak.
    WeakSignal,
    /// The session clock was not synchronized, so router log lines cannot be matched.
    ClockUnsynced,
    /// Wi-Fi power-save was on for a part of the session (session level).
    PowerSave,
    /// A VPN was active (session level; reserved, the monitor has no VPN signal).
    Vpn,
    /// The monitor did not run for a time (session level; per episode: the gap right before an
    /// episode cut at its start, ADR 0011).
    MonitorGap,
    /// Observer Trust is `polluted` (session level).
    ObserverPolluted,
    /// The host's own heavy traffic (session level).
    SelfTraffic,
    /// The monitor's own speed tests, often in the evening (session level).
    OwnSpeedTests,
    /// The ISP hop never answered, so the line and the internet are not separated (session level).
    IspHopUnknown,
    /// The gateway of a path answered none or few of the probes while the path worked, so its
    /// router layer is not measured (session level). It changes no verdict.
    GatewaySilent,
}

/// One element this incident cannot judge, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Blind {
    pub element: Element,
    pub by: BlindCause,
    pub msg: Msg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Strength {
    Weak,
    Strong,
    Confirmed,
}

/// One line of the evidence list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Evidence {
    /// The host effect this line is about; `None` for network evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suspect: Option<Suspect>,
    /// Seconds of the incident this line explains (host lines only).
    pub explains_s: f64,
    /// Points to the host (`true`) or to the network (`false`).
    pub host: bool,
    pub msg: Msg,
}

/// The detective's result for one incident.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Finding {
    pub attribution: Attribution,
    pub confidence: Confidence,
    /// Seconds the host explains (0 when no host effect applies).
    pub host_s: f64,
    /// Seconds left for the network.
    pub network_s: f64,
    /// The strongest host effect that applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_suspect: Option<Suspect>,
    pub evidence: Vec<Evidence>,
    /// What would change the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip: Option<Msg>,
    /// Likely network causes, strongest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub network_causes: Vec<NetworkCause>,
    /// Elements this incident cannot judge (section 10).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blinded: Vec<Blind>,
    /// The DNS queries of a `dns_down` incident by server class (task 0224); the support pack
    /// quotes them. None: no DNS episode, or a session before task 0224.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns_classes: Option<crate::model::DnsClassCounts>,
}

impl Finding {
    /// The DNS cause of the incident (task 0224): the first `dns_*` cause, if any.
    pub fn dns_cause(&self) -> Option<NetworkCause> {
        self.network_causes
            .iter()
            .copied()
            .find(|c| matches!(c, NetworkCause::DnsRouter | NetworkCause::DnsProvider | NetworkCause::DnsAll))
    }

    /// A test finding with attribution `Network` and nothing else, for fixtures of episodes that
    /// the attribution already kept as network-caused.
    #[cfg(any(test, feature = "test-util"))]
    pub fn network() -> Self {
        Self {
            attribution: Attribution::Network,
            confidence: Confidence::default(),
            host_s: 0.0,
            network_s: 0.0,
            main_suspect: None,
            evidence: Vec::new(),
            flip: None,
            network_causes: Vec::new(),
            blinded: Vec::new(),
            dns_classes: None,
        }
    }
}

pub fn attribute(f: &IncidentFacts) -> Finding {
    let mut r = attribute_core(f);
    blinding::apply_masking(f, &mut r);
    r.dns_classes = f.dns.map(|d| d.classes);
    r
}

fn attribute_core(f: &IncidentFacts) -> Finding {
    let t = tick_floor(f.tick_s);
    let d = f.duration_s.max(t);
    let (cands, mut evidence) = candidates::candidates(f);
    for c in &cands {
        evidence.push(Evidence {
            suspect: Some(c.suspect),
            explains_s: c.explains_s,
            host: true,
            msg: candidates::suspect_msg(c.suspect, c.explains_s),
        });
    }
    let net = network::collect(f, &mut evidence);
    let Some(main) = grade::main_suspect(&cands) else {
        return network::network_only(net, evidence, d);
    };
    let share = grade::host_share(&cands, main, &net, d);
    let g = grade::grade(main, &share, d, t);
    let observer = g.attribution.is_observer();
    Finding {
        attribution: g.attribution,
        confidence: if observer { grade::observer_confidence(f, main, d) } else { net.confidence },
        host_s: g.host_s,
        network_s: g.network_s,
        main_suspect: Some(main.suspect),
        evidence,
        flip: grade::flip_msg(g.attribution, main, g.network_s),
        network_causes: if observer { Vec::new() } else { net.causes },
        blinded: Vec::new(),
        dns_classes: None,
    }
}
