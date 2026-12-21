//! Hot add (task 0434, design EVIDENCE-AND-CANARY §3.1): in auto mode, a physical interface that
//! appears after the start becomes a path of the run, with no restart and no config edit.
//!
//! The path list only grows. A name is never added twice, so an interface that goes away and comes
//! back stays one path (gone = link not present, as FAILURE-SCENARIOS E6), and two sources that
//! see the same interface can never make a duplicate. The tick loop adopts a new path in its next
//! tick (`tick::Paths::adopt`); reading the list takes a lock for one `Arc` clone only.

use super::*;
use std::path::PathBuf;

mod limits {
    use std::time::Duration;
    /// How often the rescan reads `/sys/class/net`. A USB adapter or a late driver is a path within
    /// 10 s; the read is a few directory entries, so the cost is nothing (task 0434 Done when).
    pub(super) const RESCAN: Duration = Duration::from_secs(10);
}

/// The log line and the session note of a run in auto mode with no interface yet.
pub(crate) const WAITING: &str = "no network interface to monitor yet: the run waits for one and adds it when it appears";

/// The interfaces of the run and their roles.
pub(crate) type IfaceRoles = Vec<(String, IfaceRole)>;

/// The paths of the run, shared by the process, its sessions and their tasks. It only grows.
#[derive(Clone, Default)]
pub(crate) struct IfaceList(Arc<RwLock<Arc<IfaceRoles>>>);

impl IfaceList {
    pub(crate) fn new(ifaces: IfaceRoles) -> Self {
        Self(Arc::new(RwLock::new(Arc::new(ifaces))))
    }

    /// The paths now. The lock is held for one `Arc` clone: a reader never waits for a rescan.
    pub(crate) fn get(&self) -> Arc<IfaceRoles> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Adds the interfaces of `found` that are no path yet, in the order of `found`, and returns them.
    pub(crate) fn add_new(&self, found: IfaceRoles) -> IfaceRoles {
        let mut list = self.0.write().unwrap_or_else(|e| e.into_inner());
        let mut added: IfaceRoles = Vec::new();
        for (name, role) in found {
            if !list.iter().chain(&added).any(|(n, _)| *n == name) {
                added.push((name, role));
            }
        }
        if !added.is_empty() {
            let mut next = (**list).clone();
            next.extend(added.iter().cloned());
            *list = Arc::new(next);
        }
        added
    }
}

/// Where the run finds new interfaces in auto mode, and how often it looks.
#[derive(Clone, Debug)]
pub(crate) struct SysNet {
    pub(crate) root: PathBuf,
    pub(crate) rescan: Duration,
}

impl Default for SysNet {
    fn default() -> Self {
        Self { root: PathBuf::from(link::SYS_NET), rescan: limits::RESCAN }
    }
}

/// The supervised rescan task of a session in auto mode (`Ctx::hot_add`). Ends at the stop request.
pub(crate) async fn hot_add_loop(ctx: Ctx) -> anyhow::Result<()> {
    let Some(sys) = ctx.hot_add.clone() else {
        // Explicit mode: the session does not start this task. Wait for the stop, never restart.
        let mut rx = ctx.shutdown.clone();
        let _ = rx.wait_for(|stop| *stop).await;
        return Ok(());
    };
    let mut rx = ctx.shutdown.clone();
    let off = ctx.cfg.targets.ipv6 == lw_sense::probe::v6::Ipv6Mode::Off;
    rescan_until_stop(&sys, &ctx.ifaces, &mut rx, |ev| ctx.emit(if off { without_v6(ev) } else { ev })).await;
    Ok(())
}

/// A `link_change` without the IPv6 part of its link states: under `[targets] ipv6 = "off"` no
/// IPv6 address is stored (ADR 0012 rule 5; review 0462 r1 f2).
fn without_v6(mut ev: EventKind) -> EventKind {
    if let EventKind::LinkChange { from, to, .. } = &mut ev {
        (from.v6, to.v6) = Default::default();
    }
    ev
}

/// Runs [`rescan`] every `sys.rescan` until the stop request.
pub(crate) async fn rescan_until_stop(sys: &SysNet, list: &IfaceList, rx: &mut watch::Receiver<bool>, mut emit: impl FnMut(EventKind)) {
    while !sleep_or_stop(rx, sys.rescan).await {
        rescan(&sys.root, list, &mut emit);
    }
}

/// One rescan: adds the new physical interfaces under `root` to `list` (the filter of the start,
/// `link::list_candidates_in`, so no virtual interface) and emits one `link_change` for each, from
/// "not present" to its link now.
pub(crate) fn rescan(root: &std::path::Path, list: &IfaceList, emit: &mut impl FnMut(EventKind)) {
    for (iface, role) in list.add_new(link::list_candidates_in(root)) {
        info!(iface = %iface_alias(&iface), ?role, "a new interface appeared: it is a path of the run now");
        emit(EventKind::LinkChange { iface: iface.clone(), from: LinkState::default(), to: link::read(&iface) });
    }
}

#[cfg(test)]
#[path = "hot_add_tests.rs"]
mod tests;
