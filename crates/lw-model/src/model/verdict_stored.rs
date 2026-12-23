//! The stored form of a [`Verdict`] (task 0770, docs/CONTRACTS.md "Session format").
//!
//! A released linkwatch parses a verdict as a closed list of names. A name that it does not know
//! costs it the whole line, the whole daily file, or the evidence index. So a verdict that is newer
//! than v1.1.1 goes to disk as a value that such a reader knows, plus a mark that it ignores:
//! `RouterOrBeyond` is `mixed` with `router_unproven: true`. This file is the only place that
//! knows the two directions. Memory, the web API and the report JSON have the full name.

use super::{Envelope, EventKind, Record, Verdict};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// The value that old readers know, and whether the mark goes with it.
pub fn to_stored(v: Verdict) -> (Verdict, bool) {
    if v == Verdict::RouterOrBeyond { (Verdict::Mixed, true) } else { (v, false) }
}

/// The verdict of a stored pair. A mark beside another value says nothing: the value stands.
fn from_stored(v: Verdict, mark: bool) -> Verdict {
    if mark && v == Verdict::Mixed { Verdict::RouterOrBeyond } else { v }
}

/// The key of each stored verdict, and the key of its mark.
const KEYS: [(&str, &str); 3] = [("verdict", "router_unproven"), ("from", "from_router_unproven"), ("to", "to_router_unproven")];

/// A `#[serde(flatten, with = "...")]` module: one verdict as its two keys (a row of [`KEYS`]).
macro_rules! stored_pair {
    ($module:ident, $value:literal, $mark:literal) => {
        pub(crate) mod $module {
            use super::{Deserialize, Deserializer, Serialize, Serializer, Verdict};

            #[derive(Serialize, Deserialize)]
            struct Pair {
                #[serde(rename = $value)]
                value: Verdict,
                #[serde(rename = $mark, default, skip_serializing_if = "std::ops::Not::not")]
                mark: bool,
            }

            pub(crate) fn serialize<S: Serializer>(v: &Verdict, s: S) -> Result<S::Ok, S::Error> {
                let (value, mark) = super::to_stored(*v);
                Pair { value, mark }.serialize(s)
            }

            pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Verdict, D::Error> {
                Pair::deserialize(d).map(|p| super::from_stored(p.value, p.mark))
            }
        }
    };
}

stored_pair!(verdict, "verdict", "router_unproven");
stored_pair!(from, "from", "from_router_unproven");
stored_pair!(to, "to", "to_router_unproven");

/// [`verdict`] for a field that can be absent.
pub(crate) mod verdict_if_any {
    use super::{Deserialize, Deserializer, Serializer, Verdict};

    #[derive(Deserialize)]
    struct Pair {
        #[serde(default)]
        verdict: Option<Verdict>,
        #[serde(default)]
        router_unproven: bool,
    }

    pub(crate) fn serialize<S: Serializer>(v: &Option<Verdict>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => super::verdict::serialize(v, s),
            None => s.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Verdict>, D::Error> {
        Pair::deserialize(d).map(|p| p.verdict.map(|v| super::from_stored(v, p.router_unproven)))
    }
}

/// The fields of the event `verdict_change` on disk.
pub(crate) mod change {
    use super::{Deserialize, Deserializer, Serialize, Serializer, Verdict};

    #[derive(Serialize, Deserialize)]
    struct Stored {
        #[serde(flatten, with = "super::from")]
        from: Verdict,
        #[serde(flatten, with = "super::to")]
        to: Verdict,
        prev_duration_s: f64,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        host_stalled: bool,
    }

    pub(crate) fn serialize<S: Serializer>(from: &Verdict, to: &Verdict, prev: &f64, stalled: &bool, s: S) -> Result<S::Ok, S::Error> {
        Stored { from: *from, to: *to, prev_duration_s: *prev, host_stalled: *stalled }.serialize(s)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<(Verdict, Verdict, f64, bool), D::Error> {
        Stored::deserialize(d).map(|c| (c.from, c.to, c.prev_duration_s, c.host_stalled))
    }
}

/// The seconds of each verdict in `summary.json`, and their parts when `mixed` holds two verdicts.
const SECONDS: (&str, &str) = ("verdict_seconds", "mixed_seconds");

/// Gives the `summary.json` value `v` its stored form: the pair of its verdict, and the seconds of
/// `RouterOrBeyond` in `mixed`, with the parts beside them. [`in_full`] gives the exact values back.
pub fn summary_to_stored(v: &mut Value) {
    let (open, mixed) = (Verdict::RouterOrBeyond.as_str(), Verdict::Mixed.as_str());
    if v["verdict"] == open {
        (v["verdict"], v[KEYS[0].1]) = (mixed.into(), true.into());
    }
    let Some(seconds) = v[SECONDS.0].as_object_mut() else { return };
    let Some(part) = seconds.remove(open) else { return };
    let mut parts = serde_json::Map::from_iter([(open.to_string(), part.clone())]);
    let rest = seconds.get(mixed).cloned();
    let sum = part.as_f64().unwrap_or(0.0) + rest.as_ref().and_then(Value::as_f64).unwrap_or(0.0);
    parts.extend(rest.map(|s| (mixed.to_string(), s)));
    seconds.insert(mixed.into(), sum.into());
    v[SECONDS.1] = Value::Object(parts);
}

/// Gives every stored pair in `v` its full name, at any depth: what the web API shows, and
/// what a reader of `summary.json` gets.
pub fn in_full(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(in_full),
        Value::Object(m) => {
            for (value, mark) in KEYS {
                if m.remove(mark) == Some(Value::Bool(true)) && m.get(value).and_then(Value::as_str) == Some(Verdict::Mixed.as_str()) {
                    m.insert(value.into(), Verdict::RouterOrBeyond.as_str().into());
                }
            }
            if let Some(Value::Object(parts)) = m.remove(SECONDS.1)
                && let Some(seconds) = m.get_mut(SECONDS.0).and_then(Value::as_object_mut)
            {
                seconds.remove(Verdict::Mixed.as_str());
                seconds.extend(parts);
            }
            m.values_mut().for_each(in_full);
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// An envelope for the web API: as the stored line, with every verdict by its full name.
pub struct InFull<'a>(pub &'a Envelope);

impl Serialize for InFull<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let paired =
            matches!(&self.0.rec, Record::Event(EventKind::VerdictChange { from, to, .. }) if to_stored(*from).1 || to_stored(*to).1);
        if !paired {
            return self.0.serialize(s);
        }
        let mut v = serde_json::to_value(self.0).map_err(serde::ser::Error::custom)?;
        in_full(&mut v);
        v.serialize(s)
    }
}

#[cfg(test)]
#[path = "verdict_stored_tests.rs"]
mod tests;
