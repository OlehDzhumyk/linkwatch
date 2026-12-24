//! The free text part of `guest_names` (task 0840): the known names with what a guest reads in their
//! place, and the one reader of session ids in a text. [`Words`] is built one time for one state of
//! the names. The work for a text then depends on the length of the text, not on the number of names.

use std::borrow::Cow;
use std::collections::HashMap;

/// The shown text for a name with no neutral id (a label, a name of a door).
pub(super) const HIDDEN: &str = "[hidden]";
/// The length of the time stamp of a session id (`20260301T120000Z`).
pub(super) const STAMP_LEN: usize = 16;
/// Shorter names stay in free text: `H` or `F1` is also a part of many other words.
pub(super) const MIN_NAME: usize = 3;
/// Names that stay in free text (any case): words of our own findings and of the neutral ids. They
/// name a device or a moment, no place, and without them the text of a finding cannot be read.
pub(super) const COMMON: &[&str] = &[
    "access", "after", "all", "area", "bad", "band", "before", "booster", "building", "cable", "channel", "day", "dns", "eth", "ethernet",
    "gateway", "good", "home", "host", "internet", "isp", "lan", "level", "line", "link", "loss", "modem", "network", "night", "path",
    "place", "point", "probe", "room", "router", "session", "signal", "speed", "test", "the", "time", "type", "unit", "wan", "wifi",
    "wi-fi", "wired", "wireless",
];

/// Names in free text and what a guest reads there.
#[derive(Default)]
pub(super) struct Words {
    shown: HashMap<String, String>,
    /// The lengths of the names that start with this word ([`first_word`]), the longest first.
    lengths: HashMap<String, Vec<usize>>,
}

impl Words {
    /// `name` in free text. A name of two places (`Bedroom` in each flat) tells no one place.
    pub(super) fn add(&mut self, name: &str, shown: &str) {
        let common = COMMON.iter().any(|c| c.eq_ignore_ascii_case(name));
        let names_a_thing = name.chars().count() >= MIN_NAME && name.chars().any(char::is_alphabetic);
        if !names_a_thing || common || is_neutral(name) {
            return;
        }
        if let Some(first) = self.shown.get_mut(name) {
            if first != shown {
                *first = HIDDEN.into();
            }
            return;
        }
        self.shown.insert(name.into(), shown.into());
        let lengths = self.lengths.entry(first_word(name).into()).or_default();
        if let Err(at) = lengths.binary_search_by(|l| name.len().cmp(l)) {
            lengths.insert(at, name.len());
        }
    }

    /// `text` with each known name (whole words, the longest name at a place) replaced.
    pub(super) fn replace<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let (mut out, mut kept, mut at) = (String::new(), 0, 0);
        while at < text.len() {
            // `at` never stands inside a word: a word is passed as a whole.
            let word = first_word(&text[at..]);
            let Some((name, shown)) = self.name_at(&text[at..], word) else {
                at += word.len();
                continue;
            };
            out.push_str(&text[kept..at]);
            out.push_str(shown);
            at += name.len();
            kept = at;
        }
        if kept == 0 { Cow::Borrowed(text) } else { Cow::Owned(out + &text[kept..]) }
    }

    /// The longest known name that `text` starts with, and its shown text. `word`: the first word of `text`.
    fn name_at<'a>(&self, text: &'a str, word: &str) -> Option<(&'a str, &str)> {
        self.lengths.get(word)?.iter().find_map(|len| {
            let name = text.get(..*len)?;
            let ends = !text[*len..].chars().next().is_some_and(char::is_alphanumeric);
            self.shown.get(name).filter(|_| ends).map(|s| (name, s.as_str()))
        })
    }
}

/// The letters and digits that `text` starts with, or its one first other character.
fn first_word(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_alphanumeric()).unwrap_or(text.len());
    let end = if end == 0 { text.chars().next().map_or(0, char::len_utf8) } else { end };
    &text[..end]
}

/// Whether `name` has the form of a neutral id. The site file may use it too (`unit-2`): in a text it
/// then stays, because the text may hold our own `unit-2`.
fn is_neutral(name: &str) -> bool {
    let kind = |k: &str| matches!(k, "building" | "unit" | "room" | "point" | "place" | "type" | "area");
    name.split('/').all(|p| p.rsplit_once('-').is_some_and(|(k, n)| kind(k) && n.bytes().all(|b| b.is_ascii_digit())))
}

/// `text` with each session id `<stamp>[_<slug>][-<n>]` as `shown` gives it (`None`: it stays).
/// `shown` gets the id and the text after it.
pub(super) fn map_ids(text: &str, shown: impl Fn(&str, &str) -> Option<String>) -> Cow<'_, str> {
    let (mut out, mut kept, mut i) = (String::new(), 0, 0);
    while i < text.len() {
        let starts = !text.as_bytes()[..i].last().is_some_and(|b| is_id_byte(*b));
        if !starts || text.get(i..).and_then(stamp_at).is_none() {
            i += 1;
            continue;
        }
        let end = text.as_bytes()[i..].iter().position(|b| !is_id_byte(*b)).map_or(text.len(), |n| i + n);
        if let Some(s) = shown(&text[i..end], &text[end..]).filter(|s| *s != text[i..end]) {
            out.push_str(&text[kept..i]);
            out.push_str(&s);
            kept = end;
        }
        i = end;
    }
    if kept == 0 { Cow::Borrowed(text) } else { Cow::Owned(out + &text[kept..]) }
}

fn is_id_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// The time stamp that `text` starts with, when a session id can start there.
pub(super) fn stamp_at(text: &str) -> Option<&str> {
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
