//! The PCIe bus error counters of the cards of the monitored interfaces.

use super::sys;
use crate::model::PcieErrors;
use std::collections::HashMap;
use std::path::Path;

/// The totals since the card started. None: the file is not there or not readable.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Totals {
    correctable: Option<u64>,
    nonfatal: Option<u64>,
    fatal: Option<u64>,
}

/// The totals of the card of `iface`. None: not a PCIe device (USB, virtual), or no interface.
fn totals(root: &Path, iface: &str) -> Option<Totals> {
    let dir = root.join("sys/class/net").join(iface);
    if sys::link_name(&dir.join("device/subsystem"))? != "pci" {
        return None;
    }
    let total = |file: &str| {
        let text = sys::text(&dir.join(file))?;
        text.lines().find(|l| l.starts_with("TOTAL_ERR"))?.split_whitespace().nth(1)?.parse().ok()
    };
    Some(Totals {
        correctable: total("device/aer_dev_correctable"),
        nonfatal: total("device/aer_dev_nonfatal"),
        fatal: total("device/aer_dev_fatal"),
    })
}

/// The new errors of each PCIe card since `before`, which gets the totals of now. A card without
/// a counter goes to `not_seen`.
pub(super) fn read(root: &Path, ifaces: &[String], before: &mut HashMap<String, Totals>, not_seen: &mut Vec<String>) -> Vec<PcieErrors> {
    let new = |now: Option<u64>, then: Option<u64>| now?.checked_sub(then?);
    let mut out = Vec::new();
    for iface in ifaces {
        let Some(now) = totals(root, iface) else { continue };
        if now.correctable.is_none() || now.nonfatal.is_none() || now.fatal.is_none() {
            not_seen.push(format!("{iface}:pcie_errors"));
        }
        let then = before.insert(iface.clone(), now).unwrap_or_default();
        out.push(PcieErrors {
            iface: iface.clone(),
            correctable: new(now.correctable, then.correctable),
            nonfatal: new(now.nonfatal, then.nonfatal),
            fatal: new(now.fatal, then.fatal),
        });
    }
    out
}
