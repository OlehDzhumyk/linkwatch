//! The one place that turns a [`Report`] into the headline a person reads
//! (docs/ARCHITECTURE.md §3.1, problems P2 and P4).
//!
//! Pure: no IO, no clock. The web report calls [`headline`], and [`Basis::headline`] for a report
//! that it cached earlier. The Markdown and JSON reports (`analyze`, web export) call
//! [`headline`] without a live verdict. The support pack calls [`Basis::headline`] over all its
//! sessions, with the one fact that only it knows (other network, [`Evidence`]).
//!
//! # Rule
//!
//! The *layer verdict* says where the path broke. The *attribution* (`Episode::finding`) says
//! whether the network is to blame and how sure the analyzer is. The headline uses the layer
//! verdict of the incidents that the attribution keeps as network-caused.
//!
//! 1. The layer verdict is the live verdict, if the caller has one. `Unknown` is not a verdict:
//!    the monitor has not classified anything yet, so it counts as no live verdict.
//! 2. Otherwise it is the most frequent cause among the network incidents (task 0496): one vote
//!    per incident, the cause of its longest network-caused episode, as the count line
//!    (`Report::incidents`) counts it. Ties: more outage seconds of those episodes, then the later
//!    verdict in `key_of` order, so `SinglePath` loses every tie and `Mixed` loses every tie
//!    except the one with `SinglePath`.
//!    When the winner is `UpstreamProblem` (ISP hop unseen) and located incidents (`LineProblem`,
//!    `InternetProblem`) are at least `limits::LOCATED_SHARE_MIN` of all incidents beyond the
//!    router, the headline names the located layer with the most votes (ADR 0009 addendum).
//!    An episode names an incident only when `Episode::is_network_caused` holds (the one rule
//!    that every surface shares), and the vote counts only when its cause is neither `AllOk` nor
//!    `Unknown`. `is_network_caused` holds when all of these are true:
//!    - its attribution is `Network`, `NetworkDespiteHost` or `Mixed`. `ObserverLikely`,
//!      `ObserverConfirmed` and `Inconclusive` never set the headline layer: the first two blame
//!      the observer host, and an inconclusive incident cannot judge the element it would blame;
//!    - its origin is not `Observer`;
//!    - it is not load-provoked (a short outage during the monitor's own speed test).
//! 3. Otherwise it is `SinglePath` for a report with one interface, `AllOk` for more than one,
//!    and none for a report with no interface.
//!
//! # Sentence
//!
//! Evidence outside the incidents comes first: other network, then a changed DHCP server on the
//! LAN. A live verdict that names a failing layer keeps its own sentence over a DHCP change that
//! came more than `limits::DHCP_CHANGE_OLD_S` before the live outage began (tasks 0291, 0336).
//! The outage began at `Report::outage_start` (the analyzer follows it across restarts).
//! A plain "clean" sentence yields to router resets (`evidence`).
//! A live verdict with the stall caveat (`LiveVerdict::host_stall_caveat`, task 0364) gets the
//! stall sentence `live_host_stalled` in place of its layer sentence and its one-path sentence;
//! `Headline::verdict` stays the layer.
//! A layer beyond the router that only some of the failing paths prove has its own sentence
//! (`part_proven`, ADR 0027).
//! A live `SinglePath` with no network incident gets `single_failing`, never a clean sentence
//! (task 0420). These live sentences are one rule (`live_only::own`); the outage alert uses the
//! same rule with no report facts (`live_only::headline`).
//! A session in which no path was ever measured (every interface seen only without link and an
//! address) gets `nothing_measured`, never a healthy sentence, unless the live verdict names a
//! failure (task 0383). When even the best path measured under `limits::MIN_MEASURED_SHARE` of
//! the longest seen time it gets `little_measured` in the same way (tasks 0390 and 0398).
//! When a path had ticks without a result (nobody could read its state, task 0628), these two are
//! `nothing_read` and `little_read`: nobody saw that the path had no link.
//! A pack in which every point is polluted (`Counts::all_points_polluted`, task 0414) gets
//! `all_points_polluted`, after the evidence outside the incidents: no layer, no healthy sentence.
//! A pack in which polluted points measured and the other points have no data
//! (`Counts::only_polluted_measured`, task 0453) gets `only_polluted_measured`, in the same place:
//! never "no path was measured", which is false for the pack.
//! A layer verdict has its own sentence. For `AllOk` and `SinglePath` with no network incident,
//! in this order: `inconclusive` (incidents that could not be attributed), `degraded` (the
//! `f_degraded` finding fired), then the plain sentences. `all_ok_earlier` says "right now", so
//! it needs a live verdict; a report without one uses `all_ok_recorded`. A `SinglePath` verdict
//! with network incidents gives the health of the measured path first, then the advice. The
//! health is the availability of the path (downtime of every cause but the measuring host, as
//! `f_iface` shows it) with the inconclusive count when it is not 0, and the longest
//! network-caused outage (ADR 0002). The advice goes by the role of a configured path that never
//! had link (`IfaceReport::never_had_link`) and whose role differs from the measured one: connect
//! the cable to an Ethernet path, connect a Wi-Fi path to the Wi-Fi; else add a second path.

use crate::analyze::{Episode, IncidentKind, Report};
use crate::model::{IfaceRole, Verdict};
use std::collections::BTreeMap;

pub mod alert_text;
mod all_polluted;
pub mod canary_health;
#[cfg(test)]
mod canary_health_tests;
mod dbm;
mod dhcp_age;
mod dns_cause;
mod evidence;
mod gateway_silent;
mod host_stall;
pub mod limits;
pub mod live_only;
mod nothing_measured;
mod one_path;
mod part_proven;
mod single;
#[cfg(test)]
mod tests;
pub mod text;

pub use dbm::{SignalLimit, printed_dbm, printed_dbm_for, printed_point_dbm};
pub use dns_cause::DnsCause;
pub use evidence::Evidence;
pub use nothing_measured::{Seen, Unmeasured, unmeasured};
pub use one_path::{LiveVerdict, OnePath, ROUTER_NOT_EXCLUDED};
use single::single_path_headline;
pub use single::{Single, Unlinked};

/// What a person reads about the state of the session.
#[derive(Debug, Clone, PartialEq)]
pub struct Headline {
    /// The layer verdict that the sentence describes. `None` when there is nothing to classify.
    pub verdict: Option<Verdict>,
    /// Stable message code. The UI translates the sentence by this code (`report.vc.<code>`).
    pub code: &'static str,
    /// Values for the placeholders of the sentence.
    pub args: BTreeMap<String, String>,
    /// The sentence in English.
    pub text: String,
}

/// Headline of a report. `live` is the verdict of the running monitor; it wins when present.
pub fn headline(report: &Report, live: Option<LiveVerdict>) -> Headline {
    basis(report).headline(live)
}

/// Everything about a report that its headline needs, except the live verdict.
///
/// A caller that keeps a report for a while (the web cache) keeps this small value instead, and
/// asks it for the headline of each request with the live verdict of that moment. The result is
/// the headline that a fresh build of the same report would give.
#[derive(Debug, Clone, PartialEq)]
pub struct Basis {
    /// The layer verdict without a live verdict: the dominant cause, else the default for the
    /// number of interfaces.
    pub layer: Option<Verdict>,
    /// The counts and facts for the sentence. [`Basis::headline`] sets `one_path.live`.
    pub counts: Counts,
}

/// The [`Basis`] of a report.
pub fn basis(report: &Report) -> Basis {
    let layer = dominant_cause(report).or(match report.ifaces.len() {
        0 => None,
        1 => Some(Verdict::SinglePath),
        _ => Some(Verdict::AllOk),
    });
    let wifi_signal_med = report.ifaces.iter().find(|i| i.role == Some(IfaceRole::Wifi)).and_then(|i| i.signal_med);
    let counts = Counts {
        net: report.network_incidents,
        observer: report.observer_incidents,
        load: report.load_incidents,
        inconclusive: report.inconclusive_incidents,
        degraded: worst_degraded(report),
        gateway_silent: gateway_silent::paths(report),
        wifi_signal_med,
        single: single::single(report),
        one_path: OnePath::of(report),
        evidence: Evidence::of_report(report),
        dhcp_change_lead_s: dhcp_age::change_lead_s(report),
        unmeasured: nothing_measured::of(report),
        dns_cause: dns_cause::of(report),
        all_points_polluted: false,
        only_polluted_measured: false,
    };
    Basis { layer, counts }
}

impl Basis {
    /// The headline with the live verdict `live` (see [`headline`]).
    pub fn headline(&self, live: Option<LiveVerdict>) -> Headline {
        let live = live.filter(|l| l.verdict != Verdict::Unknown);
        let one_path = OnePath { live, ..self.counts.one_path.clone() };
        let counts = Counts { one_path, ..self.counts.clone() };
        explain_with(evidence::layer(self.layer, &counts.evidence), &counts)
    }
}

/// Every message code that [`explain_with`] can return. The UI has `vc.<code>` for each, and the
/// support pack has a Ukrainian text for each (`text::localized`). A test
/// keeps this list equal to what `explain_with` returns.
#[cfg(any(test, feature = "test-util"))]
pub const CODES: &[&str] = &[
    "other_network",
    "dhcp_server_changed",
    "router_resets",
    "all_ok_observer",
    "all_ok_earlier",
    "all_ok_recorded",
    "all_ok_load",
    "all_ok_clean",
    "inconclusive",
    "degraded",
    "gateway_silent",
    "wifi_weak",
    "wifi",
    "wired",
    "router",
    "line",
    "internet",
    "upstream",
    "line_part",
    "internet_part",
    "upstream_part",
    "router_or_beyond",
    "dns",
    "dns_router",
    "dns_router_or_upstream",
    "dns_provider",
    "dns_provider_relay",
    "dns_all",
    "mixed",
    "single_clean",
    "single_load",
    "single_health",
    "single_health_no_link",
    "single_health_no_wifi",
    "single_incidents",
    "single_line",
    "single_internet",
    "single_upstream",
    "single_dns",
    "single_failing",
    "live_host_stalled",
    "nothing_measured",
    "little_measured",
    "nothing_read",
    "little_read",
    "all_points_polluted",
    "only_polluted_measured",
    "waiting",
];

/// The incident counts and the facts that the sentence of a verdict needs besides the verdict.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Counts {
    /// Network-caused incidents (`Report::network_incidents`).
    pub net: u32,
    /// Incidents that the observer host explains.
    pub observer: u32,
    /// Drops under our own speed test.
    pub load: u32,
    /// Incidents that the analyzer could not attribute.
    pub inconclusive: u32,
    /// The interface with the longest `f_degraded` share, when the finding fired.
    pub degraded: Option<Degraded>,
    /// The measured paths whose gateway did not answer enough (`GatewayReplies::silent`, task 0525).
    pub gateway_silent: Vec<String>,
    /// Median signal (dBm) of the first Wi-Fi interface.
    pub wifi_signal_med: Option<f64>,
    /// The one measured path, when the report has exactly one (`SinglePath` sentence).
    pub single: Option<Single>,
    /// The layers that come from one path alone: their sentence says that the router itself is
    /// not excluded (ADR 0010). Also the live verdict ([`OnePath::live`]).
    pub one_path: OnePath,
    /// Facts outside the incidents that change the headline.
    pub evidence: Evidence,
    /// Seconds from the last DHCP server change to the start of the outage that is open at the
    /// end of the report (`dhcp_age::change_lead_s`). Only a live verdict reads it.
    pub dhcp_change_lead_s: Option<i64>,
    /// Nothing or almost nothing was measured (`nothing_measured::of`, tasks 0383 and 0390).
    pub unmeasured: Option<Unmeasured>,
    /// The failing DNS server class of the `dns` incidents (`dns_cause::of`, tasks 0224, 0489).
    pub dns_cause: Option<DnsCause>,
    /// Every session of a pack is a polluted point. Only a caller that compares sessions knows it
    /// (the support pack, `pack_rules::every_point_polluted`); one report never sets it.
    pub all_points_polluted: bool,
    /// Polluted points measured, and the points the pack counts have no data (the support pack,
    /// `pack_rules::only_polluted_measured`, task 0453); one report never sets it.
    pub only_polluted_measured: bool,
}

/// One interface with a long `Degraded` time (the `f_degraded` finding).
#[derive(Debug, Clone, PartialEq)]
pub struct Degraded {
    pub iface: String,
    /// Share of its ticks, in percent, rounded as the finding shows it.
    pub pct: String,
}

/// The `f_degraded` finding with the largest share of time, if any fired.
fn worst_degraded(report: &Report) -> Option<Degraded> {
    report
        .findings_msg
        .iter()
        .filter(|m| m.code == "f_degraded")
        .filter_map(|m| {
            let pct = m.args.get("pct")?;
            Some((pct.parse::<f64>().ok()?, Degraded { iface: m.args.get("iface")?.clone(), pct: pct.clone() }))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, d)| d)
}

/// The sentence for the counts of a report. `recorded` is the layer verdict of the report; the
/// live verdict (`c.one_path.live`), when set, takes its place ([`OnePath::says`]).
///
/// A report without network incidents may still have something to say next to a healthy or
/// single-path verdict: incidents that could not be attributed (`inconclusive`), or a path that
/// was degraded for a long time (`degraded`). Both come before the "healthy" sentences.
pub(crate) fn explain_with(recorded: Option<Verdict>, c: &Counts) -> Headline {
    let said = c.one_path.says(recorded);
    let verdict = said.map(|s| s.verdict);
    let first = evidence::before_layer(verdict, c)
        .or_else(|| all_polluted::headline(c.all_points_polluted))
        .or_else(|| all_polluted::only_polluted_measured(c.only_polluted_measured));
    first.unwrap_or_else(|| {
        if let Some(h) = nothing_measured::headline(c.unmeasured, c.one_path.live) {
            return h;
        }
        let own = said.and_then(|s| live_only::own(s, c));
        evidence::after_layer(own.unwrap_or_else(|| layer_sentence(verdict, c)), &c.evidence)
    })
}

/// The sentence of a layer verdict that more than one path names, or that has none of its own
/// for one path (`one_path::headline`).
fn layer_sentence(verdict: Option<Verdict>, c: &Counts) -> Headline {
    let one = |code, text: &str| Headline { verdict, code, args: BTreeMap::new(), text: text.into() };
    match verdict {
        Some(Verdict::AllOk) => all_ok_headline(verdict, c),
        Some(Verdict::WifiProblem) => match c.wifi_signal_med {
            Some(s) if crate::limits::is_weak_signal(s) => {
                let dbm = printed_dbm(s);
                let text = format!("Ethernet stayed stable while Wi-Fi failed — weak Wi-Fi signal (median {dbm} dBm).");
                with(verdict, "wifi_weak", "dbm", dbm, text)
            }
            _ => one("wifi", "Ethernet stayed stable while Wi-Fi failed — issue is on the wireless hop."),
        },
        Some(Verdict::WiredProblem) => one("wired", "Wi-Fi stayed up while the wired path failed — check Ethernet cable or port."),
        Some(Verdict::RouterProblem) => {
            one("router", "All monitored paths failed at the router — router rebooted, stalled, or LAN stopped responding.")
        }
        Some(Verdict::LineProblem) => one("line", "All paths reached the router but failed at the ISP hop — issue is on the access line."),
        Some(Verdict::InternetProblem) => one("internet", "Local network and ISP hop answered, but external internet targets timed out."),
        Some(Verdict::UpstreamProblem) => one(
            "upstream",
            "All paths reached the router but failed beyond it — the ISP hop was not seen in most of the outage, so the line and the internet cannot be told apart.",
        ),
        Some(Verdict::RouterOrBeyond) => one(
            "router_or_beyond",
            "All paths failed, and no path proves that the router answered through the whole outage — the fault is the router or the connection behind it, and they cannot be told apart.",
        ),
        Some(Verdict::Dns) => dns_cause::headline(verdict, c.dns_cause),
        Some(Verdict::Mixed) => one("mixed", "Paths failed at different points at the same time — see the incidents for each path."),
        Some(Verdict::SinglePath) => single_path_headline(verdict, c),
        Some(Verdict::Unknown) | None => one("waiting", "Waiting for enough samples to classify path health."),
    }
}

/// A headline with one named value.
fn with(verdict: Option<Verdict>, code: &'static str, k: &str, v: String, text: String) -> Headline {
    Headline { verdict, code, args: BTreeMap::from([(k.to_string(), v)]), text }
}

/// Next to a healthy or single-path verdict with no network incident, what else is true?
fn caveat(verdict: Option<Verdict>, c: &Counts) -> Option<Headline> {
    if c.net > 0 {
        return None;
    }
    if c.inconclusive > 0 {
        let n = c.inconclusive;
        return Some(with(
            verdict,
            "inconclusive",
            "n",
            n.to_string(),
            format!("{n} incident(s) could not be attributed — see the limits listed in the report."),
        ));
    }
    let Some(d) = &c.degraded else { return gateway_silent::headline(verdict, &c.gateway_silent) };
    Some(Headline {
        verdict,
        code: "degraded",
        args: BTreeMap::from([("iface".to_string(), d.iface.clone()), ("pct".to_string(), d.pct.clone())]),
        text: format!("No outages, but {} had loss or delay for {}% of the time.", d.iface, d.pct),
    })
}

fn all_ok_headline(verdict: Option<Verdict>, c: &Counts) -> Headline {
    let (net_inc, obs_inc, load_inc) = (c.net, c.observer, c.load);
    if let Some(h) = caveat(verdict, c) {
        h
    } else if obs_inc > 0 && net_inc == 0 {
        with(
            verdict,
            "all_ok_observer",
            "n",
            obs_inc.to_string(),
            format!("Network stayed healthy ({obs_inc} observer-host incident(s) excluded)."),
        )
    } else if net_inc > 0 && c.one_path.live.is_some() {
        with(
            verdict,
            "all_ok_earlier",
            "n",
            net_inc.to_string(),
            format!("Paths are healthy right now; {net_inc} earlier incident(s) recorded in this session."),
        )
    } else if net_inc > 0 {
        // No live verdict: the report cannot say how the paths are now.
        with(
            verdict,
            "all_ok_recorded",
            "n",
            net_inc.to_string(),
            format!("{net_inc} incident(s) recorded in this session; no single failing layer stands out."),
        )
    } else if load_inc > 0 {
        with(
            verdict,
            "all_ok_load",
            "n",
            load_inc.to_string(),
            format!("Network stayed healthy ({load_inc} drop(s) during our own speed test excluded)."),
        )
    } else {
        Headline {
            verdict,
            code: "all_ok_clean",
            args: BTreeMap::new(),
            text: "All monitored paths are healthy with no drops recorded.".into(),
        }
    }
}

/// The failing layer that most network incidents name: step 2 of the Rule in the module comment above.
fn dominant_cause(rep: &Report) -> Option<Verdict> {
    let counts = tally(rep);
    let winner = most_votes(counts.iter())?;
    if winner != Verdict::UpstreamProblem {
        return Some(winner);
    }
    // ADR 0009 addendum: name the located layer only when the located episodes are a fair share
    // of the incidents beyond the router; one short located incident does not speak for many.
    let votes = |pick: fn(Verdict) -> bool| counts.iter().filter(|t| pick(t.0)).map(|t| t.1).sum::<u32>();
    let located = votes(Verdict::locates_beyond_router);
    if f64::from(located) / f64::from(votes(Verdict::is_beyond_router)) >= limits::LOCATED_SHARE_MIN {
        return most_votes(counts.iter().filter(|t| t.0.locates_beyond_router()));
    }
    Some(winner)
}

/// Layer, network incident count and outage seconds (of the episodes that name the incidents)
/// of every cause that counts, in tie order: the vaguest
/// verdict first, so it loses every tie. `SinglePath` is the vaguest: one path that names no
/// layer (task 0299). `Mixed` still says that several paths failed together.
fn tally(rep: &Report) -> Vec<(Verdict, u32, f64)> {
    let mut counts: BTreeMap<usize, (Verdict, u32, f64)> = BTreeMap::new();
    let key_of = |v: Verdict| match v {
        Verdict::SinglePath => 0,
        Verdict::Mixed => 1,
        Verdict::RouterOrBeyond => 2,
        Verdict::UpstreamProblem => 3,
        Verdict::WifiProblem => 4,
        Verdict::WiredProblem => 5,
        Verdict::RouterProblem => 6,
        Verdict::LineProblem => 7,
        Verdict::InternetProblem => 8,
        Verdict::Dns => 9,
        // Never counted (skipped below); a key of their own keeps the match total.
        Verdict::AllOk => 10,
        Verdict::Unknown => 11,
    };
    // One vote per network incident, by the cause of its longest network-caused episode, as the
    // count line counts it (`Report::incidents`): a failure of two paths is one vote (task 0496).
    // The incidents need the episodes by start; the support pack joins the episodes of several
    // sessions one session after the other.
    let sorted: Vec<Episode>;
    let eps = if rep.episodes.is_sorted_by_key(|e| e.start) {
        &rep.episodes
    } else {
        sorted = {
            let mut v = rep.episodes.clone();
            v.sort_by_key(|e| e.start);
            v
        };
        &sorted
    };
    let spans = crate::analyze::incident_spans(eps);
    for ep in spans.iter().filter(|s| s.kind == IncidentKind::Network).map(|s| &eps[s.named_by]) {
        let c = ep.cause;
        if !c.names_failure() {
            continue;
        }
        let e = counts.entry(key_of(c)).or_insert((c, 0, 0.0));
        e.1 += 1;
        e.2 += ep.duration_s;
    }
    counts.into_values().collect()
}

/// The most incidents, then the most outage seconds, then the later entry in tie order.
fn most_votes<'a>(it: impl Iterator<Item = &'a (Verdict, u32, f64)>) -> Option<Verdict> {
    it.max_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.total_cmp(&b.2))).map(|t| t.0)
}
