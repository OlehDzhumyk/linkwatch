//! The names of a home (its computer, Wi-Fi networks and points) in a text of a person or of
//! another device. The masker of `lw_model` finds a value by its form; a name has none, so it is
//! found by the names that the sessions store. A name can be a part of an address (point `12` in
//! `192.0.2.12`), so both are found on the same full text, before one of them is replaced.

use crate::model::{Audience, MaskedValue, masked_values};
use std::cmp::Reverse;
use std::ops::Range;

/// A stored name and the word that a reader gets for it.
pub(super) type Name = (String, &'static str);

/// The word that the masker writes for a Wi-Fi name in a strict pack.
pub(super) const SSID: &str = "[hidden-ssid]";
pub(super) const POINT: &str = "[point]";
pub(super) const HOST: &str = "[host]";

/// A name that says nothing alone: replacing each "5" of a text would hide the numbers of the pack.
const MIN_NAME_CHARS: usize = 2;

pub(super) fn add(names: &mut Vec<Name>, raw: &str, word: &'static str) {
    let name = raw.trim();
    if name.chars().count() >= MIN_NAME_CHARS && !names.iter().any(|(n, _)| n == name) {
        names.push((name.to_string(), word));
    }
}

/// The form of the time stamp that starts a session id (`20261201T101010Z`): `0` is a digit.
const STAMP: &[u8] = b"00000000T000000Z";

/// `text` with only the time stamp of each session id: the id ends with the name of its point. The
/// note of a session names the session before it, and that point can be in no session of the pack.
pub(super) fn cut_session_ids(text: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(at) = rest.find('Z') {
        let (head, tail) = rest.split_at(at + 1);
        out.push_str(head);
        let is_stamp = head.len() >= STAMP.len()
            && head.bytes().rev().zip(STAMP.iter().rev()).all(|(b, form)| if *form == b'0' { b.is_ascii_digit() } else { b == *form });
        let in_id = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
        rest = if is_stamp && tail.starts_with('_') { tail.trim_start_matches(in_id) } else { tail };
    }
    out + rest
}

/// `text` as `to` may read it, also without `names`. A name inside a value of the masker is hidden
/// with that value. Each other name is replaced, with every value and name that overlaps it (a
/// network `Net 10` in `Net 10.0.0.1`), so no rest of one of them stays.
pub(super) fn mask_with_names(text: &str, names: &[Name], to: Audience<'_>) -> String {
    let lower = lower_same_len(text);
    let mut found: Vec<Hidden> = masked_values(text, to).into_iter().map(Hidden::value).collect();
    for (name, word) in names {
        found.extend(whole_words(text, &lower, name).into_iter().map(|place| Hidden::name(place, word)));
    }
    found.sort_by_key(|h| (h.place.start, Reverse(h.place.end), Reverse(h.name_len)));
    let (mut out, mut pos) = (String::with_capacity(text.len()), 0);
    for h in join_overlaps(found) {
        out.push_str(&text[pos..h.place.start]);
        out.push_str(&h.shown);
        pos = h.place.end;
    }
    out + &text[pos..]
}

/// A part of the text to hide.
struct Hidden {
    place: Range<usize>,
    shown: String,
    /// The length of the name that `shown` stands for; 0 for a value of the masker.
    name_len: usize,
}

impl Hidden {
    fn value(v: MaskedValue) -> Self {
        Self { name_len: 0, place: v.place, shown: v.shown }
    }

    fn name(place: Range<usize>, word: &str) -> Self {
        Self { name_len: place.len(), place, shown: word.to_string() }
    }
}

/// `found` with the parts that overlap as one part. A part inside another one reads as the outer
/// one; of two equal ones the name is first, since the masker keeps a half of a MAC. Where a name
/// crosses the end of another part, the longest name is read: an address would say a wrong thing.
fn join_overlaps(found: Vec<Hidden>) -> Vec<Hidden> {
    let mut out: Vec<Hidden> = Vec::with_capacity(found.len());
    for h in found {
        match out.last_mut().filter(|last| h.place.start < last.place.end) {
            Some(last) => {
                if h.place.end > last.place.end {
                    last.place.end = h.place.end;
                    if h.name_len > last.name_len {
                        (last.shown, last.name_len) = (h.shown, h.name_len);
                    }
                }
            }
            None => out.push(h),
        }
    }
    out
}

/// `text` in lower case with every byte position kept: a letter whose lower case has another
/// length stays.
fn lower_same_len(text: &str) -> String {
    let lower = |c: char| c.to_lowercase().next().filter(|l| c.to_lowercase().len() == 1 && l.len_utf8() == c.len_utf8()).unwrap_or(c);
    text.chars().map(lower).collect()
}

/// `next` continues the word that ends (or starts) with `edge`. A letter of another alphabet does
/// not: Ukrainian adds its endings to a Latin name.
fn same_word(edge: Option<char>, next: Option<char>) -> bool {
    next.is_some_and(|n| n.is_alphanumeric() && edge.is_none_or(|e| e.is_ascii() == n.is_ascii()))
}

/// Every whole-word `name` in `text` (`lower` is its [`lower_same_len`]), in any letter case. Each
/// search starts after the start of the match before, so the work grows linearly with the text.
fn whole_words(text: &str, lower: &str, name: &str) -> Vec<Range<usize>> {
    let (needle, mut out, mut pos) = (lower_same_len(name), Vec::new(), 0);
    while let Some(rel) = lower[pos..].find(&needle) {
        let m = pos + rel..pos + rel + name.len();
        let inside = same_word(name.chars().next(), text[..m.start].chars().next_back())
            || same_word(name.chars().next_back(), text[m.end..].chars().next());
        // After a part of a longer word the search goes on one character past its start. A step of
        // one character from `pos` instead searched the same gap again and again (quadratic).
        pos = if inside { m.start + text[m.start..].chars().next().map_or(1, char::len_utf8) } else { m.end };
        if !inside {
            out.push(m);
        }
    }
    out
}
