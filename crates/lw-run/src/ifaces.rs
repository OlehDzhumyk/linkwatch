//! The interface list of a run: the configured paths, or the physical interfaces in auto mode.

use super::*;

/// Resolve the interface list: configured ones, or auto-detected physical interfaces.
pub fn resolve_ifaces(cfg: &Config) -> Vec<(String, IfaceRole)> {
    resolve_ifaces_in(cfg, std::path::Path::new(link::SYS_NET))
}

/// [`resolve_ifaces`] with the sysfs directory `root` (a fake one in tests).
pub(crate) fn resolve_ifaces_in(cfg: &Config, root: &std::path::Path) -> Vec<(String, IfaceRole)> {
    if auto_mode(cfg) {
        link::list_candidates_in(root)
    } else {
        cfg.interfaces.iter().map(|i| (i.name.clone(), i.role.unwrap_or_else(|| link::detect_role(&i.name)))).collect()
    }
}

/// Auto mode: the config lists no interface, so the run takes the physical ones, also those that
/// appear later (task 0434).
pub fn auto_mode(cfg: &Config) -> bool {
    cfg.interfaces.is_empty()
}
