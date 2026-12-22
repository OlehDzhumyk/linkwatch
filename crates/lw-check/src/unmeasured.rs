//! The lines of what this host does not measure (task 0627): no interface, interfaces that were not
//! read, and each interface without a role.

use crate::text::net as t;
use crate::{Item, Level, Line, item, line, net};
use lw_run::{Candidates, NoPath};

/// The lines of `check`. `found`: the result of `lw_run::find_ifaces`.
pub(crate) fn lines(found: Option<&Candidates>) -> Vec<Line> {
    let no_role = found.map_or(&[][..], |c| &c.no_role);
    let first = lw_run::no_path(found).map(|why| match why {
        NoPath::Unread => unread(Level::Fail),
        NoPath::NoInterface => item(Level::Fail, t::IFACES_NAME.p(), t::IFACES_NONE.p(), Some(t::IFACES_FIX.p())),
        NoPath::NoRole => {
            let fix =
                if no_role.iter().any(|i| net::link(i).is_some_and(|l| l.present)) { t::IFACES_NO_ROLE_FIX.p() } else { t::NOT_YET.p() };
            item(Level::Fail, t::IFACES_NAME.p(), t::IFACES_NO_ROLE.p(), Some(fix))
        }
    });
    first.map(|l| l.code("no_live_path")).into_iter().chain(no_role.iter().map(|i| without_role(i))).collect()
}

/// The lines of `calibrate`: what its result does not have. A read list without an interface gives
/// none, as before.
pub fn calibration_gaps(found: Option<&Candidates>) -> Vec<Item> {
    let Some(found) = found else { return line::items(vec![unread(Level::Warn)]) };
    line::items(found.no_role.iter().map(|i| without_role(i)).collect())
}

/// No advice to list the interfaces in the config: their link cannot be read either.
fn unread(level: Level) -> Line {
    let fix = if cfg!(target_os = "linux") { t::IFACES_UNREAD_FIX.p() } else { t::NOT_YET.p() };
    item(level, t::IFACES_NAME.p(), t::IFACES_UNREAD.p(), Some(fix))
}

/// A role in the config helps only when the link can be read.
fn without_role(iface: &str) -> Line {
    let fix = if net::link(iface).is_some_and(|l| l.present) { t::IFACE_NO_ROLE_FIX.arg("iface", iface) } else { t::NOT_YET.p() };
    item(Level::Warn, t::IFACE_NO_ROLE_NAME.arg("iface", iface), t::IFACE_NO_ROLE.p(), Some(fix))
}
