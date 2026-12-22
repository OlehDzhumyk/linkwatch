//! The rules of one interface report that more than one part of the report reads.

use super::IfaceReport;

impl IfaceReport {
    /// The one "path measured" rule (tasks 0403, 0505): the interface has a tick with probes. A
    /// path without one is no path of the headline, the coverage limits or the comparison.
    pub fn measured(&self) -> bool {
        self.ticks > 0
    }

    /// A configured interface that never measured and never had link: not connected at all
    /// (`f_never_link`), as opposed to link without an address (`f_no_addr`) and to a state that
    /// nobody could read (`f_not_read`).
    pub fn never_had_link(&self) -> bool {
        !self.measured() && !self.had_link && !self.not_read()
    }

    /// A path that never measured and had ticks without a result (task 0628): nobody knows if it had
    /// link and an address in them.
    pub fn not_read(&self) -> bool {
        !self.measured() && self.no_result_ticks > 0
    }
}
