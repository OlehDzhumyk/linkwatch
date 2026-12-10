//! What a reader that is not the owner may see of a stored line (task 0483 f1, ADR 0017): a
//! `path_trace` event loses its hop addresses, and a `mark` event its note (task 0428, design
//! canary-mark-and-stats §1.2 rule 2). The owner keeps them (the ISP hop is shown to the owner
//! already). Used by `/api/events`, `/api/sessions/{id}/events` and the `/api/live` feed.

use crate::Role;
use crate::model::{Envelope, EventKind, Record};
use std::borrow::Cow;

/// The line holds a value that only the owner may see.
fn owner_only(e: &Envelope) -> bool {
    match &e.rec {
        Record::Event(EventKind::PathTrace(t)) => t.hops.iter().any(|h| h.addr.is_some()),
        Record::Event(EventKind::Mark(m)) => m.note.is_some(),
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
        _ => {}
    }
    Cow::Owned(out)
}
