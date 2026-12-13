//! The `?iface=` filter of `/api/minutes` (task 0528, review 0527 r1 f2). The owner names a path as
//! it is stored. A guest reads a MAC-form name (`wlx<MAC>`) only as its alias (`lw_model::alias_mac_names`,
//! the one masker), so a guest names the path by the alias, and a raw name matches nothing: the
//! route must not tell a guest whether a guessed MAC is a path of this host.

use crate::Role;

/// Which paths a request wants: all, or one named by `wanted`, as the reader `role` reads names.
#[derive(Debug, Clone)]
pub(super) struct IfaceFilter {
    wanted: Option<String>,
    role: Role,
}

impl IfaceFilter {
    pub(super) fn new(wanted: Option<String>, role: Role) -> Self {
        Self { wanted, role }
    }

    /// No filter: every path.
    #[cfg(test)]
    pub(super) fn all() -> Self {
        Self::new(None, Role::Owner)
    }

    /// Whether the stored path `name` is wanted.
    pub(super) fn matches(&self, name: &str) -> bool {
        match (&self.wanted, self.role.owner()) {
            (None, _) => true,
            (Some(w), true) => w == name,
            (Some(w), false) => lw_model::alias_mac_names(name) == w.as_str(),
        }
    }
}

/// The cache key part of a filter: two readers of different roles never share an answer.
impl std::fmt::Display for IfaceFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}|{}", self.wanted, self.role.owner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = "wlx00c0ca123456";

    #[test]
    fn a_guest_names_a_mac_form_path_by_its_alias_only() {
        let guest = |w: &str| IfaceFilter::new(Some(w.into()), Role::View);
        assert!(guest("wifi-usb").matches(RAW));
        assert!(!guest(RAW).matches(RAW), "a raw name matches nothing for a guest");
        assert!(guest("wlo1").matches("wlo1"));
        assert!(!guest("wlo1").matches("eth0"));
    }

    #[test]
    fn the_owner_names_a_path_as_stored() {
        let owner = |w: &str| IfaceFilter::new(Some(w.into()), Role::Owner);
        assert!(owner(RAW).matches(RAW));
        assert!(!owner("wifi-usb").matches(RAW));
        assert!(IfaceFilter::all().matches(RAW) && IfaceFilter::all().matches("wlo1"));
    }
}
