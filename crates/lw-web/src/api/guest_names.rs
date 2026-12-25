//! The names of places for a reader that is not the owner (task 0840, owner decision 2026-12-24): a
//! guest reads no name of a building, unit, room or point, no session label, and no session id with
//! the slug of a point. [`GuestNames`] is the one mapping, the same in every route:
//!
//! - A place of the site file becomes a kind and a number in the order of the file, in the same
//!   hierarchy: `B1/F1/R1` is `building-1/unit-1/room-1`. Two places stay different.
//! - A point that the site file does not hold (or no site file) becomes `place-<n>`, in the order of
//!   the first session there. The number can move: after the first session of a place is deleted, a
//!   later place can have the number of an earlier one. [`GuestNames::state`] names the state, so no
//!   cached text keeps old numbers.
//! - A session id becomes its time stamp when no other session has this stamp. When two or more
//!   sessions have one stamp, each of them gets `<stamp>.<suffix>`, and the bare stamp opens none. The
//!   suffix comes from the stored id and a random key of the process ([`SessionIds`]): without the
//!   key, a guest could test a guessed point with it. So an id with a suffix can end at a restart of
//!   the service, or when the other session is deleted; it then gives 404. An id that a guest got
//!   never opens another session while the process runs.
//!   A route finds the session from these ids only, so the answer for a stored id with a guessed
//!   point, or for a wrong suffix, is the answer for any unknown id.
//! - Free text: [`GuestNames::hide`]. It knows the names of the site file and of the stored
//!   sessions. It does not find another spelling (another case, an inflected word), a name of
//!   fewer than [`super::guest_words::MIN_NAME`] characters, or one of
//!   [`super::guest_words::COMMON`] (docs/LIMITS.md).
//!
//! [`Reader`] is who reads an answer. Every guest copy of `guest_view` takes it, so a route cannot
//! make a guest copy without the names.

use super::guest_words::{HIDDEN, STAMP_LEN, Words, map_ids, stamp_at};
use super::index::{IndexedSession, index_sessions};
use crate::site::{DoorView, Site, UnitView};
use crate::store::session_id;
use crate::{AppState, Role};
use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long the names are used before the stored sessions are read again. A new running session is
/// seen at once.
const FRESH: Duration = Duration::from_secs(30);

/// Who reads an answer: the owner reads it as stored.
#[derive(Clone)]
pub(crate) enum Reader {
    Owner,
    /// `Role::View` or `Role::Anonymous`.
    Guest(Arc<GuestNames>),
}

impl Reader {
    pub(crate) async fn of(st: &AppState, role: Role) -> Self {
        match role {
            Role::Owner => Self::Owner,
            Role::View | Role::Anonymous => Self::Guest(st.guest_names.get(st).await),
        }
    }

    pub(crate) fn names(&self) -> Option<&GuestNames> {
        match self {
            Self::Owner => None,
            Self::Guest(n) => Some(n),
        }
    }

    pub(crate) fn owner(&self) -> bool {
        self.names().is_none()
    }

    /// The stored id `id` as this reader reads it.
    pub(crate) fn session_id<'a>(&'a self, id: &'a str) -> Cow<'a, str> {
        self.names().map_or(Cow::Borrowed(id), |n| Cow::Owned(n.session_id(id)))
    }

    /// The stored id of the session that this reader calls `id`.
    pub(crate) fn stored_id<'a>(&'a self, id: &'a str) -> Option<&'a str> {
        self.names().map_or(Some(id), |n| n.stored_ids.get(id).map(String::as_str))
    }
}

/// The names of one moment, kept for [`FRESH`] and for one running session.
#[derive(Default)]
pub(crate) struct GuestNamesCache(tokio::sync::Mutex<(Option<Kept>, SessionIds)>);

/// What the ids of a guest need for the life of the process.
#[derive(Default, Clone)]
pub(crate) struct SessionIds {
    /// The random key of the suffixes, made at the first use.
    key: Option<[u8; 32]>,
    /// The stored id of the session that had a bare stamp as its id: no other session gets it.
    bare: HashMap<String, String>,
}

impl SessionIds {
    /// These ids with a key; a key that is there stays.
    pub(super) fn with_key(mut self) -> Result<Self, getrandom::Error> {
        if self.key.is_none() {
            let mut key = [0; 32];
            getrandom::fill(&mut key)?;
            self.key = Some(key);
        }
        Ok(self)
    }
}

/// `<stamp>.<suffix>`: 64 bits of the keyed hash of the stored id. Two sessions of one stamp with
/// one suffix do not occur in practice.
fn with_suffix(key: &[u8; 32], stamp: &str, stored: &str) -> String {
    let hash = Sha256::new().chain_update(key).chain_update(stored).finalize();
    hash.iter().take(8).fold(format!("{stamp}."), |id, b| format!("{id}{b:02x}"))
}

struct Kept {
    at: Instant,
    /// The running session of that moment.
    live: Option<String>,
    names: Arc<GuestNames>,
}

impl GuestNamesCache {
    pub(super) async fn get(&self, st: &AppState) -> Arc<GuestNames> {
        // One build at a time: the other readers wait for it.
        let mut state = self.0.lock().await;
        let live = st.live.read(|s| s.session.as_ref().map(Known::of_live));
        let id = live.as_ref().map(|k| k.id.clone());
        if let Some(k) = state.0.as_ref().filter(|k| k.at.elapsed() < FRESH && k.live == id) {
            return k.names.clone();
        }
        let (data_dir, index, site, ids) = (st.data_dir.clone(), st.index.clone(), st.site.clone(), state.1.clone());
        let build = move || {
            let mut known: Vec<Known> = index_sessions(&data_dir, &index).iter().map(|s| Known::of_stored(s)).collect();
            known.extend(live.filter(|l| known.iter().all(|k| k.id != l.id)));
            let mut ids = ids.with_key().inspect_err(|e| tracing::warn!("web: no names for guests: no random key: {e}")).ok()?;
            Some((GuestNames::new(site.as_deref(), known, &mut ids), ids))
        };
        // Without a key or after a panic no name is known: no id opens, and a place has its last form.
        let built = tokio::task::spawn_blocking(build).await.ok().flatten();
        let (names, ids) = built.unwrap_or_else(|| (GuestNames::default(), state.1.clone()));
        let names = Arc::new(names);
        *state = (Some(Kept { at: Instant::now(), live: id, names: names.clone() }), ids);
        names
    }
}

#[cfg(test)]
impl GuestNamesCache {
    /// While the guard lives, each reader waits for the names.
    pub(super) async fn hold(&self) -> impl Sized + '_ {
        self.0.lock().await
    }
}

/// What the mapping needs of one session.
pub(crate) struct Known {
    pub id: String,
    pub started: DateTime<Utc>,
    pub point: Option<String>,
    pub label: Option<String>,
}

impl Known {
    fn of_stored(s: &IndexedSession) -> Self {
        Self { id: s.id.clone(), started: s.started, point: s.point.clone(), label: s.label.clone() }
    }

    fn of_live(m: &crate::model::SessionMeta) -> Self {
        Self { id: m.session.clone(), started: m.started, point: m.point.clone(), label: m.label.clone() }
    }

    /// The time stamp of the name; of the start for a directory that a person named.
    fn stamp(&self) -> String {
        stamp_at(&self.id).map_or_else(|| session_id::build(self.started, None), str::to_string)
    }
}

/// See the module text. The default knows no name: every id gets its last form.
#[derive(Default)]
pub(crate) struct GuestNames {
    /// The full id of a building, unit, room or point, and its neutral id.
    places: HashMap<String, String>,
    /// The id of a unit type, the name of a fixed area.
    types: HashMap<String, String>,
    areas: HashMap<String, String>,
    /// The doors of a unit (by its full id) without their labels.
    doors: HashMap<String, Vec<DoorView>>,
    /// The id for a guest by the stored id, and back.
    guest_ids: HashMap<String, String>,
    stored_ids: HashMap<String, String>,
    words: Words,
    /// The key of [`SessionIds`]; `None` in the default.
    key: Option<[u8; 32]>,
    /// See [`Self::state`].
    state: u64,
}

impl GuestNames {
    pub(crate) fn new(site: Option<&Site>, mut sessions: Vec<Known>, ids: &mut SessionIds) -> Self {
        let mut n = Self { key: ids.key, ..Self::default() };
        site.into_iter().for_each(|s| n.add_site(s));
        sessions.sort_by(|a, b| (a.started, &a.id).cmp(&(b.started, &b.id)));
        n.add_ids(&sessions, ids);
        let mut state = std::hash::DefaultHasher::new();
        let mut free = 0;
        for s in sessions {
            (&s.id, n.session_id(&s.id), &s.point, &s.label).hash(&mut state);
            if let Some(p) = s.point.filter(|p| !n.places.contains_key(p)) {
                free += 1;
                n.add_place(&p, &p, format!("place-{free}"));
            }
            s.label.iter().for_each(|l| n.words.add(l, HIDDEN));
        }
        n.state = state.finish();
        n
    }

    /// The ids for a guest of all sessions.
    fn add_ids(&mut self, sessions: &[Known], ids: &mut SessionIds) {
        let mut of_stamp = HashMap::<String, u32>::new();
        sessions.iter().for_each(|s| *of_stamp.entry(s.stamp()).or_default() += 1);
        for s in sessions {
            let stamp = s.stamp();
            let alone = of_stamp.get(&stamp) == Some(&1) && ids.bare.get(&stamp).is_none_or(|first| *first == s.id);
            let shown = if alone {
                ids.bare.insert(stamp.clone(), s.id.clone());
                stamp
            } else {
                // Without a key the session has no id that opens.
                let Some(key) = &self.key else { continue };
                with_suffix(key, &stamp, &s.id)
            };
            if stamp_at(&s.id).is_none() {
                self.words.add(&s.id, &shown);
            }
            self.stored_ids.insert(shown.clone(), s.id.clone());
            self.guest_ids.insert(s.id.clone(), shown);
        }
    }

    /// The state of the sessions behind the names: a cached text of another state is old. The site
    /// file does not change while the process runs.
    pub(crate) fn state(&self) -> u64 {
        self.state
    }

    fn add_site(&mut self, site: &Site) {
        let (mut units, mut rooms, mut points) = (0, 0, 0);
        for (i, b) in site.view().into_iter().enumerate() {
            let building = format!("building-{}", i + 1);
            self.add_place(b.id, b.name, building.clone());
            for u in b.floors.iter().flat_map(|f| &f.units) {
                units += 1;
                let unit = format!("{building}/unit-{units}");
                self.add_place(&u.full_id, u.label, unit.clone());
                for r in &u.rooms {
                    rooms += 1;
                    self.add_place(r.full_id.unwrap_or(r.name), r.name, format!("{unit}/room-{rooms}"));
                }
                for p in &u.points {
                    points += 1;
                    self.add_place(p.full_id, p.name, format!("{unit}/point-{points}"));
                }
                self.add_unit_parts(u);
            }
        }
    }

    /// The type, the fixed areas and the doors of a unit.
    fn add_unit_parts(&mut self, u: &UnitView<'_>) {
        let next = format!("type-{}", self.types.len() + 1);
        let shown = self.types.entry(u.type_id.into()).or_insert(next).clone();
        self.words.add(u.type_id, &shown);
        for a in &u.fixed {
            let next = format!("area-{}", self.areas.len() + 1);
            let shown = self.areas.entry(a.name.into()).or_insert(next).clone();
            self.words.add(a.name, &shown);
        }
        u.doors.iter().filter_map(|d| d.label.as_ref()).for_each(|l| self.words.add(l, HIDDEN));
        let bare = u.doors.iter().map(|d| DoorView { label: None, ..d.clone() }).collect();
        self.doors.insert(u.full_id.clone(), bare);
    }

    /// A place with its full id `id` and its `name`; `shown`: its neutral id.
    fn add_place(&mut self, id: &str, name: &str, shown: String) {
        let slug = session_id::build(DateTime::UNIX_EPOCH, Some(id)).split_off(STAMP_LEN + 1);
        for word in [id, &slug] {
            self.words.add(word, &shown);
        }
        for word in [name, last(id)] {
            self.words.add(word, last(&shown));
        }
        self.places.insert(id.into(), shown);
    }

    /// The neutral id of a point, room, unit or building by its full id.
    pub(crate) fn place(&self, id: &str) -> &str {
        self.places.get(id).map_or("place", String::as_str)
    }

    /// The neutral name of a place: the last part of [`Self::place`].
    pub(crate) fn place_name(&self, id: &str) -> &str {
        last(self.place(id))
    }

    pub(crate) fn type_name(&self, id: &str) -> &str {
        self.types.get(id).map_or("type", String::as_str)
    }

    pub(crate) fn area_name(&self, name: &str) -> &str {
        self.areas.get(name).map_or("area", String::as_str)
    }

    pub(crate) fn doors(&self, unit: &str) -> &[DoorView] {
        self.doors.get(unit).map_or(&[], Vec::as_slice)
    }

    /// The stored id `id` for a guest. A session that is not known (deleted): its time stamp, with a
    /// suffix when the bare stamp opens another session, or nothing for a directory that a person named.
    pub(crate) fn session_id(&self, id: &str) -> String {
        if let Some(shown) = self.guest_ids.get(id) {
            return shown.clone();
        }
        let stamp = stamp_at(id).unwrap_or_default();
        match &self.key {
            Some(key) if self.stored_ids.contains_key(stamp) => with_suffix(key, stamp, id),
            _ => stamp.to_string(),
        }
    }

    /// A session at `point` for a comparison or a pack. The id is a part of it, so two sessions at
    /// one place stay different.
    pub(crate) fn session_label(&self, id: &str, point: Option<&str>, host: &str) -> String {
        format!("{} ({})", point.map_or(host, |p| self.place(p)), self.session_id(id))
    }

    /// Free text: each stored session id as a guest reads it, and each known name as its neutral id
    /// (whole words). A text that is a code of ours (`wifi`, `all_ok`) loses the ids only.
    pub(crate) fn hide(&self, text: &str) -> Option<String> {
        let ids = map_ids(text, |id, rest| self.id_in_text(id, rest));
        let code = text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b));
        if !code && let Cow::Owned(out) = self.words.replace(&ids) {
            return Some(out);
        }
        match ids {
            Cow::Owned(out) => Some(out),
            Cow::Borrowed(_) => None,
        }
    }

    /// The id `id` of a text as a guest reads it; `rest`: the text after it. A stamp with no point
    /// stays when it is no stored id, or when it is the start of an id that a guest copy has made.
    fn id_in_text(&self, id: &str, rest: &str) -> Option<String> {
        let made = rest.starts_with('.') && rest.get(..17).is_some_and(|s| self.stored_ids.contains_key(&format!("{id}{s}")));
        let known = self.guest_ids.contains_key(id) || id[STAMP_LEN..].starts_with('_');
        (known && !made).then(|| self.session_id(id))
    }

    /// The names of places and labels only, for a line of the journal: the ids there have their own rule.
    pub(super) fn hide_words<'a>(&self, text: &'a str) -> Cow<'a, str> {
        self.words.replace(text)
    }

    /// [`Self::hide`] on every string of `v`.
    pub(crate) fn hide_value(&self, v: &mut serde_json::Value) {
        use serde_json::Value;
        match v {
            Value::String(s) => self.hide(s).into_iter().for_each(|t| *s = t),
            Value::Array(a) => a.iter_mut().for_each(|v| self.hide_value(v)),
            Value::Object(m) => m.values_mut().for_each(|v| self.hide_value(v)),
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
}

/// The last part of a full id.
fn last(id: &str) -> &str {
    id.rsplit('/').next().unwrap_or(id)
}
