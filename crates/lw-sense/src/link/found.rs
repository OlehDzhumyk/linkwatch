//! The answers of the interface lists that also say what is missing (task 0627).

use crate::model::IfaceRole;

/// The interfaces that a run can measure, and those that it cannot, because the system does not
/// give their role.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Candidates {
    pub paths: Vec<(String, IfaceRole)>,
    /// Not measured: a wrong role gives wrong verdicts. The configuration can give the role.
    pub no_role: Vec<String>,
}

impl Candidates {
    /// The names of the interfaces, first those with a role.
    pub fn into_names(self) -> impl Iterator<Item = String> {
        self.paths.into_iter().map(|(n, _)| n).chain(self.no_role)
    }
}

/// Each interface with its role; None: the system does not say it.
impl FromIterator<(String, Option<IfaceRole>)> for Candidates {
    fn from_iter<I: IntoIterator<Item = (String, Option<IfaceRole>)>>(ifaces: I) -> Self {
        let mut out = Self::default();
        for (name, role) in ifaces {
            match role {
                Some(role) => out.paths.push((name, role)),
                None => out.no_role.push(name),
            }
        }
        out
    }
}

/// The interfaces that can hold an address of this host ([`super::address_names_in`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressNames {
    pub names: Vec<String>,
    /// False: the interfaces were not read, so `names` has only the configured ones, and the host can
    /// have others.
    pub all_read: bool,
}
