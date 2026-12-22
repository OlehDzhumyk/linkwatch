//! The proofs from the NVD configurations: A1 and N1 of the spec.

use super::cpe::Cpe;
use super::{AProof, Target};
use crate::vuln::products::ProductId;
use crate::vuln::records::{CpeMatch, CveRecord, NvdConfig, NvdNode};
use crate::vuln::types::{Channel, ReasonCode};
use crate::vuln::version::{Bound, Firmware, Position, Range, Version};
use std::cmp::Ordering;

/// N1, a complete NVD range. Only [`prove_range`] makes it.
pub(super) struct RangeProof {
    reason: ReasonCode,
    upper: Option<Bound>,
}

impl RangeProof {
    pub fn reason(&self) -> ReasonCode {
        self.reason
    }

    pub fn into_upper(self) -> Option<Bound> {
        self.upper
    }
}

/// The RouterOS channels that an entry is for (`sw_edition`).
#[derive(Clone, Copy, PartialEq)]
enum Channels {
    Each,
    One(Channel),
}

impl Channels {
    fn read(text: &str, target: &Target) -> Option<Self> {
        // Only RouterOS has channels. A token that is not listed is not read; it is never "each".
        let has_channels = target.product == ProductId::Routeros;
        match text {
            "*" => Some(Self::Each),
            "-" if has_channels => Some(Self::One(Channel::Stable)),
            "ltr" if has_channels => Some(Self::One(Channel::LongTerm)),
            "testing" if has_channels => Some(Self::One(Channel::Testing)),
            _ => None,
        }
    }

    fn include(self, firmware: &Firmware) -> bool {
        match self {
            Self::Each => true,
            Self::One(channel) => firmware.channel == Some(channel),
        }
    }
}

enum Versions {
    Range(Range),
    Exact(Version),
}

/// One entry of our CPE that is read completely.
struct Entry {
    versions: Versions,
    channels: Channels,
}

impl Entry {
    fn read(m: &CpeMatch, target: &Target) -> Option<Self> {
        let cpe = our_cpe(m, target)?;
        if !m.vulnerable || m.extra || !cpe.has_no_other_field() {
            return None;
        }
        let channels = Channels::read(cpe.sw_edition(), target)?;
        let scheme = target.product.scheme();
        let bound = |text: &str, inclusive| Version::parse(scheme, text).map(|version| Bound { version, inclusive });
        let lower = match (&m.start_including, &m.start_excluding) {
            (None, None) => None,
            (Some(text), None) => Some(bound(text, true)?),
            (None, Some(text)) => Some(bound(text, false)?),
            (Some(_), Some(_)) => return None,
        };
        let upper = match (&m.end_including, &m.end_excluding) {
            (None, None) => None,
            (Some(text), None) => Some(bound(text, true)?),
            (None, Some(text)) => Some(bound(text, false)?),
            (Some(_), Some(_)) => return None,
        };
        let versions = match (cpe.is_any_version(), upper) {
            (true, Some(upper)) if cpe.update() == "*" => Versions::Range(Range::new(lower, upper)?),
            (false, None) if lower.is_none() => Versions::Exact(Version::from_cpe(scheme, cpe.version(), cpe.update())?),
            _ => return None,
        };
        Some(Self { versions, channels })
    }

    /// `None`: a comparison has no result.
    fn holds(&self, firmware: &Firmware) -> Option<bool> {
        match &self.versions {
            Versions::Range(range) => Some(range.position(&firmware.version)? == Position::Inside),
            Versions::Exact(version) => Some(version.compare(&firmware.version)? == Ordering::Equal),
        }
    }
}

fn our_cpe(m: &CpeMatch, target: &Target) -> Option<Cpe> {
    Cpe::parse(&m.criteria).filter(|cpe| cpe.is("o", target.vendor, &target.cpe_product))
}

/// A configuration that we cannot attribute to another vendor counts as ours: it can only stop a proof.
fn config_names_vendor(config: &NvdConfig, target: &Target) -> bool {
    let entry_names = |m: &CpeMatch| Cpe::parse(&m.criteria).is_none_or(|cpe| cpe.may_name_vendor(target.vendor));
    config.nodes.is_empty() || config.nodes.iter().any(|node| node.cpe_match.is_empty() || node.cpe_match.iter().any(entry_names))
}

pub(super) fn names_vendor(record: &CveRecord, target: &Target) -> bool {
    record.configurations.iter().any(|config| config_names_vendor(config, target))
}

/// Point 3 of N1: we know each field of the configuration, and the logic is an AND of OR nodes.
fn is_read(config: &NvdConfig) -> bool {
    let operator = match config.operator.as_deref() {
        Some("AND") => true,
        None | Some("OR") => config.nodes.len() == 1,
        Some(_) => false,
    };
    let node_is_read = |node: &NvdNode| {
        let entries = node.cpe_match.iter().all(|m| !m.extra && Cpe::parse(&m.criteria).is_some());
        node.operator.as_deref() == Some("OR") && node.negate != Some(true) && !node.extra && entries
    };
    operator && config.negate != Some(true) && !config.extra && config.nodes.iter().all(node_is_read)
}

/// The one node that names our CPE and the other nodes. `Err`: no node, or more than one.
fn split_nodes<'a>(config: &'a NvdConfig, target: &Target) -> Result<(&'a NvdNode, Vec<&'a NvdNode>), ReasonCode> {
    let names_us = |node: &&NvdNode| node.cpe_match.iter().any(|m| our_cpe(m, target).is_some());
    let (ours, others): (Vec<_>, Vec<_>) = config.nodes.iter().partition(names_us);
    match ours[..] {
        [node] => Ok((node, others)),
        [] => Err(ReasonCode::MixedProducts),
        _ => Err(ReasonCode::NotRead),
    }
}

/// A node holds our hardware: only for a picked Archer, without a revision and without a bound.
fn holds_hardware(node: &NvdNode, target: &Target) -> bool {
    let Some(hardware) = &target.hardware else {
        return false;
    };
    node.cpe_match.iter().any(|m| {
        let no_bound = [&m.start_including, &m.start_excluding, &m.end_including, &m.end_excluding].iter().all(|b| b.is_none());
        let cpe = Cpe::parse(&m.criteria).filter(|cpe| cpe.is("h", target.vendor, hardware));
        !m.vulnerable && !m.extra && no_bound && cpe.is_some_and(|cpe| matches!(cpe.version(), "-" | "*") && cpe.is_any_after_version())
    })
}

/// A1: an entry holds the firmware, and each other node holds our hardware.
pub(super) fn prove_affected(record: &CveRecord, target: &Target, firmware: &Firmware) -> Option<AProof> {
    record.configurations.iter().filter(|config| is_read(config)).find_map(|config| {
        let (ours, others) = split_nodes(config, target).ok()?;
        if !others.iter().all(|node| holds_hardware(node, target)) {
            return None;
        }
        let entries = ours.cpe_match.iter().filter_map(|m| Entry::read(m, target));
        entries.filter(|e| e.channels.include(firmware) && e.holds(firmware) == Some(true)).map(proof_of).next()
    })
}

fn proof_of(entry: Entry) -> AProof {
    match entry.versions {
        Versions::Range(range) => AProof { reason: ReasonCode::InRange, upper: Some(range.upper().clone()) },
        Versions::Exact(_) => AProof { reason: ReasonCode::ExactMatch, upper: None },
    }
}

/// N1. `Err` holds the reason to show.
pub(super) fn prove_range(record: &CveRecord, target: &Target, firmware: &Firmware) -> Result<RangeProof, ReasonCode> {
    let mut reasons = Vec::new();
    if !matches!(record.status.as_str(), "Analyzed" | "Modified") {
        reasons.push(ReasonCode::NotRead);
    }
    let mut ends_below = Vec::new();
    let configs: Vec<_> = record.configurations.iter().filter(|config| config_names_vendor(config, target)).collect();
    if configs.is_empty() {
        reasons.push(ReasonCode::OtherProduct);
    }
    for config in configs {
        match check_config(config, target, firmware) {
            Ok(ends) => ends_below.extend(ends),
            Err(reason) => reasons.push(reason),
        }
    }
    if let Some(reason) = reasons.into_iter().min() {
        return Err(reason);
    }
    if !firmware.plain_release {
        return Err(ReasonCode::PreRelease);
    }
    let upper = super::nearest_end(ends_below);
    let reason = match &upper {
        None => ReasonCode::BelowRange,
        Some(end) if end.inclusive => ReasonCode::AboveLastListed,
        Some(_) => ReasonCode::FixedIn,
    };
    Ok(RangeProof { reason, upper })
}

/// Points 3 to 6 of N1 for one configuration. `Ok`: the firmware is outside each range; the ends of
/// the ranges below it, for its channel.
fn check_config(config: &NvdConfig, target: &Target, firmware: &Firmware) -> Result<Vec<Bound>, ReasonCode> {
    if !is_read(config) {
        return Err(ReasonCode::NotRead);
    }
    let (ours, _) = split_nodes(config, target)?;
    let other_channel = if firmware.channel.is_some() { ReasonCode::ChannelDiffers } else { ReasonCode::ChannelUnknown };
    let mut reasons = Vec::new();
    let mut ends = Vec::new();
    let mut for_our_channel = false;
    for m in &ours.cpe_match {
        let Some(entry) = Entry::read(m, target) else {
            reasons.push(if our_cpe(m, target).is_some() { ReasonCode::NotRead } else { ReasonCode::MixedProducts });
            continue;
        };
        let applies = entry.channels.include(firmware);
        for_our_channel |= applies;
        match (entry.holds(firmware), entry.versions) {
            (None, _) => reasons.push(ReasonCode::BuildUnknown),
            // An entry for our channel that holds the version, and A1 did not take it: the hardware has no proof.
            (Some(true), _) => reasons.push(if applies { ReasonCode::HardwareUnmatched } else { other_channel }),
            (Some(false), Versions::Exact(_)) => reasons.push(ReasonCode::ListIncomplete),
            (Some(false), Versions::Range(range)) => {
                if applies && range.position(&firmware.version) == Some(Position::Above) {
                    ends.push(range.upper().clone());
                }
            }
        }
    }
    match reasons.into_iter().min() {
        Some(reason) => Err(reason),
        None if !for_our_channel => Err(other_channel),
        None => Ok(ends),
    }
}

fn our_entries<'a>(record: &'a CveRecord, target: &'a Target) -> impl Iterator<Item = (&'a CpeMatch, Cpe)> {
    let entries = record.configurations.iter().flat_map(|c| &c.nodes).flat_map(|n| &n.cpe_match);
    entries.filter_map(|m| Some((m, our_cpe(m, target)?)))
}

pub(super) fn fixed_texts<'a>(record: &'a CveRecord, target: &'a Target) -> impl Iterator<Item = &'a str> {
    our_entries(record, target).filter_map(|(m, _)| m.end_excluding.as_deref())
}

/// For example `NVD: >=6.34 <6.49.7 (stable)`.
pub(super) fn evidence<'a>(record: &'a CveRecord, target: &'a Target) -> impl Iterator<Item = String> + 'a {
    our_entries(record, target).map(|(m, cpe)| {
        let bounds = [(">=", &m.start_including), (">", &m.start_excluding), ("<=", &m.end_including), ("<", &m.end_excluding)];
        let mut words: Vec<String> = bounds.iter().filter_map(|(sign, text)| Some(format!("{sign}{}", text.as_ref()?))).collect();
        if !cpe.is_any_version() || words.is_empty() {
            words.push(cpe.version().to_string());
        }
        if !matches!(cpe.update(), "*" | "-") {
            words.push(cpe.update().to_string());
        }
        match Channels::read(cpe.sw_edition(), target) {
            Some(Channels::Each) => {}
            Some(Channels::One(Channel::Stable)) => words.push("(stable)".to_string()),
            _ => words.push(format!("({})", cpe.sw_edition())),
        }
        format!("NVD: {}", words.join(" "))
    })
}
