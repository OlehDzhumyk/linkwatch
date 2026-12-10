//! What a reader that is not the owner may see of a stored line (task 0483 f1, ADR 0017): a
//! `path_trace` event loses its hop addresses. The owner keeps them (the ISP hop is shown to the
//! owner already). Used by `/api/events`, `/api/sessions/{id}/events` and the `/api/live` feed.

use crate::Role;
use crate::model::{Envelope, EventKind, Record};
use std::borrow::Cow;

/// `env` as `role` may see it. No copy when nothing is taken away.
pub(crate) fn for_role(env: &Envelope, role: Role) -> Cow<'_, Envelope> {
    let has_addr = |e: &Envelope| matches!(&e.rec, Record::Event(EventKind::PathTrace(t)) if t.hops.iter().any(|h| h.addr.is_some()));
    if role == Role::Owner || !has_addr(env) {
        return Cow::Borrowed(env);
    }
    let mut out = env.clone();
    if let Record::Event(EventKind::PathTrace(t)) = &mut out.rec {
        for h in &mut t.hops {
            h.addr = None;
        }
    }
    Cow::Owned(out)
}
