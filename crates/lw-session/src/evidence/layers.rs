//! The layer of each path in a bundle (ADR 0018 D6: "layer per path" of the short time line): the
//! path state other than `ok` and `unknown` that the bundle holds most often from onset to end.
//! It counts stored states; it judges nothing. Samples count one each, an aggregate its
//! `not_ok_ticks` for its `top_not_ok`.
//!
//! A path made from a MAC has its stored name in the index and its alias in the bundle (task
//! 0486, ADR 0018 D5 MAC row): every name is compared and shown by its alias.

use crate::model::{EvidenceBundle, PathState, iface_alias};
use chrono::{DateTime, Utc};
use std::collections::BTreeMap;

/// One path and its most frequent bad state; `None` when the bundle has no such state for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathLayer {
    pub iface: String,
    pub state: Option<PathState>,
}

fn counted(s: PathState) -> bool {
    !matches!(s, PathState::Ok | PathState::Unknown)
}

/// The paths of `paths` first (in that order, by alias, once each), then every other path of the
/// bundle with a bad state, by name.
pub fn path_layers(b: &EvidenceBundle, paths: &[String]) -> Vec<PathLayer> {
    let (from, to) = (b.window.onset, b.window.end);
    let mut counts: BTreeMap<String, BTreeMap<&'static str, (PathState, u64)>> = BTreeMap::new();
    let mut add = |iface: &str, s: PathState, n: u64| {
        if counted(s) && n > 0 {
            counts.entry(iface_alias(iface).into_owned()).or_default().entry(s.as_str()).or_insert((s, 0)).1 += n;
        }
    };
    for v in &b.samples {
        let ts = v.get("ts").and_then(|t| t.as_str()).and_then(|t| t.parse::<DateTime<Utc>>().ok());
        let state = v.get("state").cloned().and_then(|s| serde_json::from_value::<PathState>(s).ok());
        if let (Some(ts), Some(iface), Some(s)) = (ts, v.get("iface").and_then(|i| i.as_str()), state)
            && ts >= from
            && ts <= to
        {
            add(iface, s, 1);
        }
    }
    for a in b.aggregates.iter().filter(|a| a.from >= from && a.from <= to) {
        if let Some(s) = a.top_not_ok {
            add(&a.iface, s, u64::from(a.not_ok_ticks));
        }
    }
    let top = |iface: &str| {
        // The most frequent; on a tie the first by name, so the result does not depend on order.
        counts.get(iface).and_then(|m| {
            m.values().fold(None, |best: Option<(PathState, u64)>, &(s, n)| match best {
                Some((_, b)) if b >= n => best,
                _ => Some((s, n)),
            })
        })
    };
    let mut named: Vec<String> = Vec::new();
    for p in paths.iter().map(|p| iface_alias(p).into_owned()) {
        if !named.contains(&p) {
            named.push(p);
        }
    }
    let mut out: Vec<PathLayer> = named.iter().map(|p| PathLayer { iface: p.clone(), state: top(p).map(|t| t.0) }).collect();
    for iface in counts.keys().filter(|k| !named.contains(k)) {
        out.push(PathLayer { iface: iface.clone(), state: top(iface).map(|t| t.0) });
    }
    out
}

#[cfg(test)]
#[path = "layers_tests.rs"]
mod tests;
