//! The sentence of a live verdict that can come from a stall of the measuring host (task 0364).
//!
//! The monitor shows the layer that the paths show, with the stall mark of the same tick
//! ([`LiveVerdict::host_stall_caveat`]). The sentence names the host first and the layer only as
//! "not confirmed": a person must not read a network fault where the host is to blame. It takes
//! the place of the layer sentence and of the one-path sentence ("not confirmed as a network
//! fault" already says that the router is not excluded). The UI has its own words with the same
//! meaning and the same `layer` argument (`vc.live_host_stalled` in `locale_en.ts`).

use super::{Headline, LiveVerdict};
use std::collections::BTreeMap;

/// The message code of the stall view.
pub(super) const CODE: &str = "live_host_stalled";

/// The stall sentence for `live`, or `None` when it has no stall caveat.
pub(super) fn headline(live: LiveVerdict) -> Option<Headline> {
    if !live.host_stall_caveat() {
        return None;
    }
    let layer = live.verdict.as_str();
    let text = format!(
        "The measuring host stalled; its probes can have timed out on the host. The paths show {layer}, not confirmed as a network fault."
    );
    let args = BTreeMap::from([("layer".to_string(), layer.to_string())]);
    Some(Headline { verdict: Some(live.verdict), code: CODE, args, text })
}
