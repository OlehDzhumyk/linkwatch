//! The sentence of a one-path report: health first, then the advice that separates Wi-Fi from
//! the line (task 0193).

use super::{Counts, Headline, caveat, with};
use crate::analyze::{IfaceReport, Report};
use crate::model::{IfaceRole, Verdict};
use std::collections::BTreeMap;

/// The one measured path of a report, and a configured path that never had link.
#[derive(Debug, Clone, PartialEq)]
pub struct Single {
    /// The only interface with probes (`ticks > 0`); a report with two or more has no `Single`.
    pub iface: String,
    /// Its role, `None` when unknown: the advice of a clean path depends on it ([`Advice`]).
    pub role: Option<IfaceRole>,
    /// Its availability in percent, as the `f_iface` finding shows it (three decimals): downtime of
    /// every cause but the measuring host, inconclusive and load episodes included.
    pub pct: String,
    /// Its longest network-caused outage (`Episode::is_network_caused`) in whole seconds. An
    /// inconclusive, observer or load episode is no network outage (ADR 0002).
    pub longest: String,
    /// A configured second path of the other role that never had link (`f_never_link`); the
    /// advice is then to connect it, not to add a second path.
    pub unlinked: Option<Unlinked>,
}

/// A configured path that never had link, by its role: the advice depends on what it needs.
#[derive(Debug, Clone, PartialEq)]
pub enum Unlinked {
    /// An Ethernet interface: connect the cable.
    Cable(String),
    /// A Wi-Fi interface that never joined a network: connect it to the Wi-Fi.
    Wifi(String),
}

impl Unlinked {
    /// The configured path among `ifaces` that never had link and whose role has advice and
    /// differs from the role of the measured path (`measured`): a second path of the same role
    /// does not separate Wi-Fi from the line. Ethernet comes first; a path of another or unknown
    /// role has no advice of its own.
    fn of(ifaces: &[IfaceReport], measured: Option<IfaceRole>) -> Option<Self> {
        let first = |role| {
            (measured != Some(role))
                .then(|| ifaces.iter().find(|i| i.never_had_link() && i.role == Some(role)))
                .flatten()
                .map(|i| i.iface.clone())
        };
        first(IfaceRole::Ethernet).map(Self::Cable).or_else(|| first(IfaceRole::Wifi).map(Self::Wifi))
    }
}

/// The measured path of a report with exactly one interface with probes, else `None` (no
/// measured interface, or two or more).
pub(super) fn single(report: &Report) -> Option<Single> {
    let mut measured = report.ifaces.iter().filter(|i| i.measured());
    let path = measured.next()?;
    if measured.next().is_some() {
        return None;
    }
    Some(Single {
        iface: path.iface.clone(),
        role: path.role,
        pct: format!("{:.3}", path.availability_pct),
        longest: format!("{:.0}", longest_network_outage_s(report, &path.iface)),
        unlinked: Unlinked::of(&report.ifaces, path.role),
    })
}

/// The longest network-caused episode of `iface`, in seconds; 0 without one.
fn longest_network_outage_s(report: &Report, iface: &str) -> f64 {
    report.episodes.iter().filter(|e| e.iface == iface && e.is_network_caused()).map(|e| e.duration_s).fold(0.0, f64::max)
}

/// The `advice` arg of `single_clean` and `single_load` that sends a path of no Wi-Fi role to a
/// second path, not to a cable (task 0294). The Ukrainian text reads it.
pub(super) const ADVICE_SECOND_PATH: &str = "second_path";

/// What a clean single path advises: a cable beside Wi-Fi, or a second path of any kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Advice {
    /// A Wi-Fi path, or one of unknown role: connect Ethernet alongside it.
    Cable,
    /// An Ethernet or other path: a cable is there already, so add a second path.
    SecondPath,
}

impl Advice {
    fn of(single: Option<&Single>) -> Self {
        match single.and_then(|s| s.role) {
            Some(IfaceRole::Ethernet | IfaceRole::Other) => Self::SecondPath,
            Some(IfaceRole::Wifi) | None => Self::Cable,
        }
    }

    fn arg(self) -> &'static str {
        match self {
            Self::Cable => "cable",
            Self::SecondPath => ADVICE_SECOND_PATH,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::Cable => "connect Ethernet alongside Wi-Fi to isolate Wi-Fi vs ISP faults",
            Self::SecondPath => "add a second path to tell a fault of this path from the line",
        }
    }
}

/// The sentence of a single path with no network incident: clean, or drops under our own speed
/// test only. `None` when the path had network incidents.
fn no_incident_headline(verdict: Option<Verdict>, c: &Counts) -> Option<Headline> {
    if c.net > 0 {
        return None;
    }
    let advice = Advice::of(c.single.as_ref());
    let mut args = BTreeMap::from([("advice".to_string(), advice.arg().to_string())]);
    let words = advice.text();
    if c.load > 0 {
        let n = c.load;
        args.insert("n".into(), n.to_string());
        let text = format!("Monitoring a single path: no drops except {n} during our own speed test ({words}).");
        return Some(Headline { verdict, code: "single_load", args, text });
    }
    let text = format!("Monitoring a single path cleanly ({words}).");
    Some(Headline { verdict, code: "single_clean", args, text })
}

pub(super) fn single_path_headline(verdict: Option<Verdict>, c: &Counts) -> Headline {
    if let Some(h) = caveat(verdict, c).or_else(|| no_incident_headline(verdict, c)) {
        return h;
    }
    let n = c.net;
    let Some(s) = &c.single else {
        return with(
            verdict,
            "single_incidents",
            "n",
            n.to_string(),
            format!("Single monitored path had {n} incident(s); add a second path to separate Wi-Fi from the line."),
        );
    };
    // The availability is that of the path, as the `f_iface` finding shows it: downtime of every
    // cause but the measuring host. So the sentence says so, and names the inconclusive incidents
    // in it when there are some.
    let inc = c.inconclusive;
    let inc_clause = if inc > 0 { format!(", including {inc} incident(s) that could not be attributed to a cause") } else { String::new() };
    let health = format!(
        "The single measured path {} was up {}% of the time (counting downtime of every cause except the measuring host{inc_clause}); longest network-caused outage {} s ({n} incident(s)).",
        s.iface, s.pct, s.longest
    );
    let mut args = BTreeMap::from([
        ("iface".to_string(), s.iface.clone()),
        ("pct".to_string(), s.pct.clone()),
        ("longest".to_string(), s.longest.clone()),
        ("n".to_string(), n.to_string()),
    ]);
    // No argument when there is none: each language adds the clause when the argument is there.
    if inc > 0 {
        args.insert("inconclusive".into(), inc.to_string());
    }
    let (code, text) = match &s.unlinked {
        Some(Unlinked::Cable(cable)) => {
            args.insert("cable".into(), cable.clone());
            ("single_health_no_link", format!("{health} {cable} never had link: connect the cable to separate Wi-Fi from the line."))
        }
        Some(Unlinked::Wifi(wifi)) => {
            args.insert("wifi".into(), wifi.clone());
            (
                "single_health_no_wifi",
                format!("{health} {wifi} never joined a Wi-Fi network: connect it to the Wi-Fi to separate Wi-Fi from the line."),
            )
        }
        None => ("single_health", format!("{health} Add a second path to separate Wi-Fi from the line.")),
    };
    Headline { verdict, code, args, text }
}
