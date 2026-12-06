//! The link state and traffic counters of every interface, read once per tick, and the events of
//! their changes.

use super::*;
use lw_sense::counters::Counters;

/// What the last tick read of every interface.
#[derive(Default)]
pub(super) struct LinkTrack {
    links: HashMap<String, LinkState>,
    counters: HashMap<String, Counters>,
}

impl LinkTrack {
    /// Reads the link state and the traffic since the last tick of `iface`. Emits a `LinkChange`
    /// event when the link state changed.
    pub(super) fn read(&mut self, ctx: &Ctx, iface: &str) -> (LinkState, Traffic) {
        let l = link::read(iface);
        if let Some(prev) = self.links.get(iface)
            && link_key(prev) != link_key(&l)
        {
            ctx.emit(EventKind::LinkChange { iface: iface.to_string(), from: prev.clone(), to: l.clone() });
        }
        self.links.insert(iface.to_string(), l.clone());
        let counters = Counters::read(iface);
        let traffic = counters.since(self.counters.insert(iface.to_string(), counters));
        (l, traffic)
    }
}
