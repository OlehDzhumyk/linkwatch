//! Hot add (task 0434, design EVIDENCE-AND-CANARY §3.1): in auto mode, a physical interface that
//! appears after the start becomes a path of the run, with no restart and no config edit.
//!
//! The path list only grows. A name is never added twice, so an interface that goes away and comes
//! back stays one path (gone = link not present, as FAILURE-SCENARIOS E6), and two sources that
//! see the same interface can never make a duplicate. The tick loop adopts a new path in its next
//! tick (`tick::Paths::adopt`); reading the list takes a lock for one `Arc` clone only.

use super::*;
use link::Candidates;
use std::path::PathBuf;

mod limits {
    use std::time::Duration;
    /// How often the rescan reads `/sys/class/net`. A USB adapter or a late driver is a path within
    /// 10 s; the read is a few directory entries, so the cost is nothing (task 0434 Done when).
    pub(super) const RESCAN: Duration = Duration::from_secs(10);
}

/// The log line and the session note of a run in auto mode with no interface yet.
pub(crate) const WAITING: &str = "no network interface to monitor yet: the run waits for one and adds it when it appears";

/// The session note of a run in auto mode that cannot read the interfaces: "there is none" would be
/// a guess (task 0627). No advice to list them in the config: their link cannot be read either, so
/// each tick would be a false outage.
pub(crate) const LIST_UNREAD: &str = if cfg!(target_os = "linux") {
    "the network interfaces of this system cannot be read, so none is measured: make /sys/class/net readable for the service; the run reads it again and adds each interface, with no restart"
} else {
    "the network interfaces of this system cannot be read, so none is measured: this build cannot measure on this system yet"
};

/// The session note of an interface that is not measured, because the system does not give its role.
pub(crate) fn no_role_note(iface: &str) -> String {
    no_role_text(iface, link::read(iface).is_some_and(|l| l.present))
}

/// `link_read`: the link of the interface can be read, so a role in the config is enough to measure it.
fn no_role_text(iface: &str, link_read: bool) -> String {
    let advice =
        if link_read { "set its role under [[interfaces]] to measure it" } else { "this build cannot measure it on this system yet" };
    format!("{iface}: this system does not say if it is Wi-Fi or Ethernet, so it is not measured; {advice}")
}

/// The interfaces of the run and their roles.
pub(crate) type IfaceRoles = Vec<(String, IfaceRole)>;

/// What the run knows that it does not measure (task 0627). Always empty on Linux with a readable
/// `/sys/class/net`.
#[derive(Default)]
struct Unmeasured {
    /// The interfaces without a role. Each one has its note in the session.
    no_role: Vec<String>,
    /// The interfaces were never read.
    list_unread: bool,
}

/// The paths of the run, shared by the process, its sessions and their tasks. It only grows.
#[derive(Clone, Default)]
pub(crate) struct IfaceList {
    paths: Arc<RwLock<Arc<IfaceRoles>>>,
    unmeasured: Arc<Mutex<Unmeasured>>,
}

impl From<IfaceRoles> for IfaceList {
    fn from(ifaces: IfaceRoles) -> Self {
        Self::new(ifaces)
    }
}

/// None: the interfaces were not read.
impl From<Option<Candidates>> for IfaceList {
    fn from(found: Option<Candidates>) -> Self {
        let list_unread = found.is_none();
        let Candidates { paths, no_role } = found.unwrap_or_default();
        Self { unmeasured: Arc::new(Mutex::new(Unmeasured { no_role, list_unread })), ..Self::new(paths) }
    }
}

impl IfaceList {
    pub(crate) fn new(ifaces: IfaceRoles) -> Self {
        Self { paths: Arc::new(RwLock::new(Arc::new(ifaces))), unmeasured: Arc::default() }
    }

    fn unmeasured(&self) -> std::sync::MutexGuard<'_, Unmeasured> {
        self.unmeasured.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What a new session notes about its interfaces: that they were not read, each one without a
    /// role, or that there is none yet.
    pub(crate) fn notes(&self) -> Vec<String> {
        let u = self.unmeasured();
        let found = (!u.list_unread).then(|| Candidates { paths: self.get().to_vec(), no_role: u.no_role.clone() });
        match no_path(found.as_ref()) {
            Some(NoPath::Unread) => vec![LIST_UNREAD.into()],
            Some(NoPath::NoInterface) => vec![WAITING.into()],
            Some(NoPath::NoRole) | None => u.no_role.iter().map(|n| no_role_note(n)).collect(),
        }
    }

    /// Takes the interfaces without a role of one rescan, and returns those that have no note yet.
    /// A path stays a path: it had a role before.
    fn new_without_role(&self, no_role: Vec<String>) -> Vec<String> {
        let paths = self.get();
        let mut u = self.unmeasured();
        u.list_unread = false;
        u.no_role.retain(|n| !paths.iter().any(|(p, _)| p == n)); // its role is known now
        let new = |n: &String| !u.no_role.contains(n) && !paths.iter().any(|(p, _)| p == n);
        let new: Vec<String> = no_role.into_iter().filter(new).collect();
        u.no_role.extend(new.iter().cloned());
        new
    }

    /// The paths now. The lock is held for one `Arc` clone: a reader never waits for a rescan.
    pub(crate) fn get(&self) -> Arc<IfaceRoles> {
        self.paths.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Adds the interfaces of `found` that are no path yet, in the order of `found`, and returns them.
    pub(crate) fn add_new(&self, found: IfaceRoles) -> IfaceRoles {
        let mut list = self.paths.write().unwrap_or_else(|e| e.into_inner());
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
/// "not present" to its link now, when that link can be read.
pub(crate) fn rescan(root: &std::path::Path, list: &IfaceList, emit: &mut impl FnMut(EventKind)) {
    take(link::list_candidates_in(root), list, emit);
}

/// The result of one rescan. None: the interfaces were not read. The paths stay, and the next
/// rescan reads again; no note, because one failed read says nothing about the interfaces, and a
/// system that can never read them has its note from the start of the session.
fn take(found: Option<Candidates>, list: &IfaceList, emit: &mut impl FnMut(EventKind)) {
    let Some(Candidates { paths, no_role }) = found else { return };
    for (iface, role) in list.add_new(paths) {
        info!(iface = %iface_alias(&iface), ?role, "a new interface appeared: it is a path of the run now");
        // A link that nobody read is no link change (the rule of `tick/links.rs`).
        if let Some(to) = link::read(&iface) {
            emit(EventKind::LinkChange { iface: iface.clone(), from: LinkState::default(), to });
        }
    }
    for iface in list.new_without_role(no_role) {
        let text = no_role_note(&iface);
        warn!("{}", alias_mac_names(&text));
        emit(EventKind::Note { text });
    }
}

#[cfg(test)]
#[path = "hot_add_tests.rs"]
mod tests;
