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
    let mut measured = report.ifaces.iter().filter(|i| i.ticks > 0);
    let path = measured.next()?;
    if measured.next().is_some() {
        return None;
    }
    Some(Single {
        iface: path.iface.clone(),
        pct: format!("{:.3}", path.availability_pct),
        longest: format!("{:.0}", longest_network_outage_s(report, &path.iface)),
        unlinked: Unlinked::of(&report.ifaces, path.role),
    })
}

/// The longest network-caused episode of `iface`, in seconds; 0 without one.
fn longest_network_outage_s(report: &Report, iface: &str) -> f64 {
    report.episodes.iter().filter(|e| e.iface == iface && e.is_network_caused()).map(|e| e.duration_s).fold(0.0, f64::max)
}

pub(super) fn single_path_headline(verdict: Option<Verdict>, c: &Counts) -> Headline {
    if let Some(h) = caveat(verdict, c) {
        return h;
    }
    if c.net == 0 && c.load > 0 {
        let n = c.load;
        return with(
            verdict,
            "single_load",
            "n",
            n.to_string(),
            format!(
                "Monitoring a single path: no drops except {n} during our own speed test (connect Ethernet alongside Wi-Fi to isolate Wi-Fi vs ISP faults)."
            ),
        );
    }
    if c.net == 0 {
        return Headline {
            verdict,
            code: "single_clean",
            args: BTreeMap::new(),
            text: "Monitoring a single path cleanly (connect Ethernet alongside Wi-Fi to isolate Wi-Fi vs ISP faults).".into(),
        };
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
        ("inconclusive".to_string(), inc.to_string()),
        ("longest".to_string(), s.longest.clone()),
        ("n".to_string(), n.to_string()),
    ]);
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
