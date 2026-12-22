//! The interface list of a run: the configured paths, or the physical interfaces in auto mode.

use super::*;
pub use link::Candidates;

/// The paths to measure: the configured interfaces, or the physical ones in auto mode. An empty list
/// does not say if there is none or if nobody could read them: a caller that tells the person
/// which one asks [`find_ifaces`].
pub fn resolve_ifaces(cfg: &Config) -> Vec<(String, IfaceRole)> {
    find_ifaces(cfg).unwrap_or_default().paths
}

/// The interfaces of the configuration or of auto mode, with those that have no role. None: nobody can
/// read the interfaces of this system. A role in the configuration does not help there: a path whose
/// link nobody can ever read is not measured (docs/design/platform-signals.md 5.1).
pub fn find_ifaces(cfg: &Config) -> Option<Candidates> {
    find_ifaces_in(cfg, std::path::Path::new(link::SYS_NET))
}

/// [`find_ifaces`] with the sysfs directory `root` (a fake one in tests).
pub(crate) fn find_ifaces_in(cfg: &Config, root: &std::path::Path) -> Option<Candidates> {
    if auto_mode(cfg) { link::list_candidates_in(root) } else { link::READS_LINKS.then(|| configured(cfg, link::detect_role)) }
}

/// The configured interfaces. The role of the configuration wins; `detect` gives the others, None
/// when the system does not say it.
fn configured(cfg: &Config, detect: impl Fn(&str) -> Option<IfaceRole>) -> Candidates {
    cfg.interfaces.iter().map(|i| (i.name.clone(), i.role.or_else(|| detect(&i.name)))).collect()
}

/// Why a run has no path to measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoPath {
    /// Nobody could read the interfaces.
    Unread,
    /// There are interfaces, but the system gives the role of none.
    NoRole,
    /// The interfaces were read, and there is none.
    NoInterface,
}

/// The one rule for the notes of the run and the lines of `check` (task 0627). `found` is the result
/// of [`find_ifaces`]. None: there is a path.
pub fn no_path(found: Option<&Candidates>) -> Option<NoPath> {
    match found {
        None => Some(NoPath::Unread),
        Some(c) if !c.paths.is_empty() => None,
        Some(c) if !c.no_role.is_empty() => Some(NoPath::NoRole),
        Some(_) => Some(NoPath::NoInterface),
    }
}

/// Auto mode: the config lists no interface, so the run takes the physical ones, also those that
/// appear later (task 0434).
pub fn auto_mode(cfg: &Config) -> bool {
    cfg.interfaces.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0627: the configuration gives the role that the system does not, and wins over the one
    /// that it does. An interface without a role is no path, and its name is kept.
    #[test]
    fn the_configured_role_wins_and_no_role_is_no_path() {
        use IfaceRole::{Ethernet, Other, Wifi};
        // (role in the config, role of the system, role of the path)
        let rows = [
            (Some(Wifi), None, Some(Wifi)),
            (Some(Wifi), Some(Ethernet), Some(Wifi)),
            (None, Some(Ethernet), Some(Ethernet)),
            (None, Some(Other), Some(Other)),
            (None, None, None),
        ];
        for (role, system, want) in rows {
            let iface = config::IfaceConfig { name: "net7".into(), role };
            let found = configured(&Config { interfaces: vec![iface], ..Default::default() }, |_| system);
            let paths: Vec<_> = want.map(|r| ("net7".to_string(), r)).into_iter().collect();
            let no_role = if want.is_none() { vec!["net7".to_string()] } else { Vec::new() };
            assert_eq!(found, Candidates { paths, no_role }, "config {role:?}, system {system:?}");
        }
    }

    /// Task 0628: a system that never gives a link has no path, also with a role in the config.
    #[test]
    fn a_configured_path_needs_a_system_that_reads_links() {
        let iface = config::IfaceConfig { name: "net7".into(), role: Some(IfaceRole::Wifi) };
        let found = find_ifaces(&Config { interfaces: vec![iface], ..Default::default() });
        assert_eq!(no_path(found.as_ref()), (!cfg!(target_os = "linux")).then_some(NoPath::Unread));
    }
}
