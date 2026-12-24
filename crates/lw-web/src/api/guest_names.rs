//! The names of places for a reader that is not the owner (task 0840, owner decision 2026-12-24): a
//! guest reads no name of a building, unit, room or point, no session label, and no session id with
//! the slug of a point. [`GuestNames`] is the one mapping, the same in every route:
//!
//! - A place of the site file becomes a kind and a number in the order of the file, in the same
//!   hierarchy: `B1/F1/R1` is `building-1/unit-1/room-1`. Two places stay different.
//! - A point that the site file does not hold (or no site file) becomes `place-<n>`, in the order of
//!   the first session there.
//! - A session id becomes its time stamp. More sessions of one stamp get `.2`, `.3`: a stored id
//!   never holds a dot there. A route finds the session from that id only, so the answer for a
//!   stored id with a guessed point is the answer for any wrong id.
//! - Free text: [`GuestNames::hide`]. It knows the names of the site file and of the stored
//!   sessions. It does not find another spelling (another case, an inflected word), a name of
//!   fewer than [`MIN_NAME`] characters, or one of [`COMMON`].
//!
//! [`Reader`] is who reads an answer. Every guest copy of `guest_view` takes it, so a route cannot
//! make a guest copy without the names.

use super::index::{IndexedSession, index_sessions};
use crate::site::{DoorView, Site, UnitView};
use crate::store::session_id;
use crate::{AppState, Role};
use chrono::{DateTime, Utc};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The shown text for a name with no neutral id (a label, a name of a door).
const HIDDEN: &str = "[hidden]";
/// The length of the time stamp of a session id (`20260301T120000Z`).
const STAMP_LEN: usize = 16;
/// Shorter names stay in free text: `H` or `F1` is also a part of many other words.
const MIN_NAME: usize = 3;
/// Names that stay in free text (any case): words of our own findings and of the neutral ids. They
/// name a device or a moment, no place, and without them the text of a finding cannot be read.
const COMMON: &[&str] = &[
    "access", "after", "all", "area", "bad", "band", "before", "booster", "building", "cable", "channel", "day", "dns", "eth", "ethernet",
    "gateway", "good", "home", "host", "internet", "isp", "lan", "level", "line", "link", "loss", "modem", "network", "night", "path",
    "place", "point", "probe", "room", "router", "session", "signal", "speed", "test", "the", "time", "type", "unit", "wan", "wifi",
    "wi-fi", "wired", "wireless",
];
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
pub(crate) struct GuestNamesCache(tokio::sync::Mutex<Option<Kept>>);

struct Kept {
    at: Instant,
    /// The running session of that moment.
    live: Option<String>,
    names: Arc<GuestNames>,
}

impl GuestNamesCache {
    async fn get(&self, st: &AppState) -> Arc<GuestNames> {
        // One build at a time: the other readers wait for it.
        let mut kept = self.0.lock().await;
        let live = st.live.read(|s| s.session.as_ref().map(Known::of_live));
        let id = live.as_ref().map(|k| k.id.clone());
        if let Some(k) = kept.as_ref().filter(|k| k.at.elapsed() < FRESH && k.live == id) {
            return k.names.clone();
        }
        let (data_dir, index, site) = (st.data_dir.clone(), st.index.clone(), st.site.clone());
        let build = move || {
            let mut known: Vec<Known> = index_sessions(&data_dir, &index).iter().map(|s| Known::of_stored(s)).collect();
            known.extend(live.filter(|l| known.iter().all(|k| k.id != l.id)));
            GuestNames::new(site.as_deref(), known)
        };
        // A build that panicked knows no name: every id and place then has its last form, no real one.
        let names = Arc::new(tokio::task::spawn_blocking(build).await.unwrap_or_default());
        *kept = Some(Kept { at: Instant::now(), live: id, names: names.clone() });
        names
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
    /// Names in free text and what a guest reads there, the longest first.
    words: Vec<(String, String)>,
}

impl GuestNames {
    pub(crate) fn new(site: Option<&Site>, mut sessions: Vec<Known>) -> Self {
        let mut n = Self::default();
        site.into_iter().for_each(|s| n.add_site(s));
        // An id that is a bare stamp keeps it, so a guest id in a text never reads as another session.
        sessions.sort_by_cached_key(|s| (s.stamp() != s.id, s.started, s.id.clone()));
        for s in &sessions {
            n.add_session(s);
        }
        sessions.sort_by(|a, b| (a.started, &a.id).cmp(&(b.started, &b.id)));
        let mut free = 0;
        for s in sessions {
            if let Some(p) = s.point.filter(|p| !n.places.contains_key(p)) {
                free += 1;
                n.add_place(&p, &p, format!("place-{free}"));
            }
            s.label.iter().for_each(|l| n.add_word(l, HIDDEN));
        }
        n.words.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        n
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
        self.add_word(u.type_id, &shown);
        for a in &u.fixed {
            let next = format!("area-{}", self.areas.len() + 1);
            let shown = self.areas.entry(a.name.into()).or_insert(next).clone();
            self.add_word(a.name, &shown);
        }
        u.doors.iter().filter_map(|d| d.label.as_ref()).for_each(|l| self.add_word(l, HIDDEN));
        let bare = u.doors.iter().map(|d| DoorView { label: None, ..d.clone() }).collect();
        self.doors.insert(u.full_id.clone(), bare);
    }

    /// A place with its full id `id` and its `name`; `shown`: its neutral id.
    fn add_place(&mut self, id: &str, name: &str, shown: String) {
        let slug = session_id::build(DateTime::UNIX_EPOCH, Some(id)).split_off(STAMP_LEN + 1);
        for word in [id, &slug] {
            self.add_word(word, &shown);
        }
        for word in [name, last(id)] {
            self.add_word(word, last(&shown));
        }
        self.places.insert(id.into(), shown);
    }

    fn add_session(&mut self, s: &Known) {
        let stamp = s.stamp();
        let nth = |n: usize| if n == 1 { stamp.clone() } else { format!("{stamp}.{n}") };
        let free = (1..).map(nth).find(|id| !self.stored_ids.contains_key(id)).unwrap_or_default();
        if stamp_at(&s.id).is_none() {
            self.add_word(&s.id, &free);
        }
        self.stored_ids.insert(free.clone(), s.id.clone());
        self.guest_ids.insert(s.id.clone(), free);
    }

    /// `name` in free text. A name of two places (`Bedroom` in each flat) tells no one place.
    fn add_word(&mut self, name: &str, shown: &str) {
        let common = COMMON.iter().any(|c| c.eq_ignore_ascii_case(name));
        let names_a_thing = name.chars().count() >= MIN_NAME && name.chars().any(char::is_alphabetic);
        if !names_a_thing || common || is_neutral(name) {
            return;
        }
        match self.words.iter_mut().find(|(w, _)| w == name) {
            Some((_, first)) if first != shown => *first = HIDDEN.into(),
            Some(_) => {}
            None => self.words.push((name.into(), shown.into())),
        }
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

    /// The stored id `id` for a guest. A session that is not known (deleted): its time stamp, or
    /// nothing for a directory that a person named.
    pub(crate) fn session_id(&self, id: &str) -> String {
        self.guest_ids.get(id).cloned().unwrap_or_else(|| stamp_at(id).unwrap_or_default().to_string())
    }

    /// A session at `point` for a comparison or a pack. The id is a part of it, so two sessions at
    /// one place stay different.
    pub(crate) fn session_label(&self, id: &str, point: Option<&str>, host: &str) -> String {
        format!("{} ({})", point.map_or(host, |p| self.place(p)), self.session_id(id))
    }

    /// Free text: each stored session id as a guest reads it, and each known name as its neutral id
    /// (whole words). A text that is a code of ours (`wifi`, `all_ok`) loses the ids only.
    pub(crate) fn hide(&self, text: &str) -> Option<String> {
        let ids = self.hide_ids(text);
        let mut out = ids.clone().unwrap_or_else(|| text.to_string());
        let code = text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b));
        let mut changed = ids.is_some();
        for (name, shown) in self.words.iter().filter(|_| !code) {
            if let Some(t) = replace_word(&out, name, shown) {
                (out, changed) = (t, true);
            }
        }
        changed.then_some(out)
    }

    /// Each `<stamp>[_<slug>][-<n>]` of `text`: a known id as a guest reads it, else the bare stamp when a slug follows.
    fn hide_ids(&self, text: &str) -> Option<String> {
        let (mut out, mut kept, mut i) = (String::new(), 0, 0);
        while i < text.len() {
            let starts = !text.as_bytes()[..i].last().is_some_and(|b| is_id_byte(*b));
            let Some(stamp) = text.get(i..).filter(|_| starts).and_then(stamp_at) else {
                i += 1;
                continue;
            };
            let end = text.as_bytes()[i..].iter().position(|b| !is_id_byte(*b)).map_or(text.len(), |n| i + n);
            let id = &text[i..end];
            let shown = self.guest_ids.get(id).map(String::as_str).or_else(|| id[STAMP_LEN..].starts_with('_').then_some(stamp));
            if let Some(shown) = shown.filter(|s| *s != id) {
                out.push_str(&text[kept..i]);
                out.push_str(shown);
                kept = end;
            }
            i = end;
        }
        (kept > 0).then(|| out + &text[kept..])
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

/// Whether `name` has the form of a neutral id. The site file may use it too (`unit-2`): in a text it
/// then stays, because the text may hold our own `unit-2`.
fn is_neutral(name: &str) -> bool {
    let kind = |k: &str| matches!(k, "building" | "unit" | "room" | "point" | "place" | "type" | "area");
    name.split('/').all(|p| p.rsplit_once('-').is_some_and(|(k, n)| kind(k) && n.bytes().all(|b| b.is_ascii_digit())))
}

fn is_id_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// The time stamp that `text` starts with, when a session id can start there.
fn stamp_at(text: &str) -> Option<&str> {
    let stamp = text.get(..STAMP_LEN)?;
    let form = stamp.bytes().enumerate().all(|(i, b)| match i {
        8 => b == b'T',
        15 => b == b'Z',
        0..=7 | 9..=14 => b.is_ascii_digit(),
        _ => false,
    });
    let ends = text.as_bytes().get(STAMP_LEN).is_none_or(|b| !b.is_ascii_alphanumeric());
    (form && ends).then_some(stamp)
}

/// `text` with each whole word `name` replaced; `None`: no such word.
fn replace_word(text: &str, name: &str, shown: &str) -> Option<String> {
    let in_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let (mut out, mut kept) = (String::new(), 0);
    for (at, _) in text.match_indices(name) {
        let end = at + name.len();
        if !in_word(text[..at].chars().next_back()) && !in_word(text[end..].chars().next()) {
            out.push_str(&text[kept..at]);
            out.push_str(shown);
            kept = end;
        }
    }
    (kept > 0).then(|| out + &text[kept..])
}
