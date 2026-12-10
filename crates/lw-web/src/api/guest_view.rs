//! What a reader that is not the owner may see of a stored line (task 0483 f1, ADR 0017): a
//! `path_trace` event loses its hop addresses, and a `mark` event its note (task 0428, design
//! canary-mark-and-stats §1.2 rule 2). A sample or a `link_change` event loses the host's global
//! IPv6 address and the IPv6 gateway (task 0462: the address holds the home's delegated prefix).
//! The owner keeps them (the ISP hop is shown to the owner already). Used by `/api/events`,
//! `/api/sessions/{id}/events`, the `/api/live` feed and `/api/status`.

use crate::Role;
use crate::model::{Envelope, EventKind, LinkState, Record, Sample};
use std::borrow::Cow;

/// The line holds a value that only the owner may see.
fn owner_only(e: &Envelope) -> bool {
    match &e.rec {
        Record::Event(EventKind::PathTrace(t)) => t.hops.iter().any(|h| h.addr.is_some()),
        Record::Event(EventKind::Mark(m)) => m.note.is_some(),
        Record::Event(EventKind::LinkChange { from, to, .. }) => has_v6_address(from) || has_v6_address(to),
        Record::Sample(s) => has_v6_address(&s.link),
        _ => false,
    }
}

/// `env` as `role` may see it. No copy when nothing is taken away.
pub(crate) fn for_role(env: &Envelope, role: Role) -> Cow<'_, Envelope> {
    if role == Role::Owner || !owner_only(env) {
        return Cow::Borrowed(env);
    }
    let mut out = env.clone();
    match &mut out.rec {
        Record::Event(EventKind::PathTrace(t)) => t.hops.iter_mut().for_each(|h| h.addr = None),
        Record::Event(EventKind::Mark(m)) => m.note = None,
        Record::Event(EventKind::LinkChange { from, to, .. }) => [from, to].into_iter().for_each(drop_v6_address),
        Record::Sample(s) => drop_v6_address(&mut s.link),
        _ => {}
    }
    Cow::Owned(out)
}

/// The link state holds an IPv6 address that only the owner may see.
pub(crate) fn has_v6_address(l: &LinkState) -> bool {
    l.v6.ipv6.is_some() || l.v6.gateway6.is_some()
}

fn drop_v6_address(l: &mut LinkState) {
    (l.v6.ipv6, l.v6.gateway6) = (None, None);
}

/// The last sample of a path as a reader that is not the owner may see it; `None`: as stored.
pub(crate) fn sample_for(s: &Sample, role: Role) -> Option<Sample> {
    (role != Role::Owner && has_v6_address(&s.link)).then(|| {
        let mut out = s.clone();
        drop_v6_address(&mut out.link);
        out
    })
}
