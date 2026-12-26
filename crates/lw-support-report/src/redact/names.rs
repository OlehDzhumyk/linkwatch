//! The names of a home (its computer, Wi-Fi networks and points) in a text of a person or of
//! another device. The masker of `lw_model` finds a value by its form; a name has none, so it is
//! found by the names that the sessions store. A name can be a part of an address (point `12` in
//! `192.0.2.12`), so the places of both are found on the same text, before one of them is replaced.

use crate::model::{Audience, mask_text};
use std::cmp::Reverse;
use std::ops::Range;

/// A stored name and the character that takes its place until the masker ran. A character of no
/// text and no bracket: the masker reads a name after the word "ssid" up to a bracket, so a word
/// such as `[point]` inside a Wi-Fi name would leave the rest of it.
pub(super) type Name = (String, char);

pub(super) const SSID: char = '\u{E000}';
pub(super) const POINT: char = '\u{E001}';
pub(super) const HOST: char = '\u{E002}';
/// What a reader gets for each kind of name. The Wi-Fi word is the one of the masker.
const WORDS: [(char, &str); 3] = [(SSID, "[hidden-ssid]"), (POINT, "[point]"), (HOST, "[host]")];
/// Stands for a part of an address run to see if the masker needs that part.
const PROBE: char = '\u{E003}';

/// A name that says nothing alone: replacing each "5" of a text would hide the numbers of the pack.
const MIN_NAME_CHARS: usize = 2;

/// The word that tells the masker that a Wi-Fi name follows. As a name it says nothing, and
/// without the word the masker would not find the Wi-Fi name.
const SSID_WORD: &str = "ssid";

/// How far an address is read to each side of a name: the longest IPv6 text with a prefix has 49
/// characters. The limit keeps the work linear in the text.
const MAX_ADDRESS: usize = 64;

pub(super) fn add(names: &mut Vec<Name>, raw: &str, mark: char) {
    let name = raw.trim();
    let says_nothing = name.chars().count() < MIN_NAME_CHARS || name.eq_ignore_ascii_case(SSID_WORD);
    if !says_nothing && !names.iter().any(|(n, _)| n == name) {
        names.push((name.to_string(), mark));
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

/// `text` with the mark of each name in the place of the name.
pub(super) fn put_marks(text: &str, names: &[Name]) -> String {
    let (mut out, mut pos) = (String::with_capacity(text.len()), 0);
    for (place, mark) in places(text, names) {
        out.push_str(&text[pos..place.start]);
        out.push(mark);
        pos = place.end;
    }
    out + &text[pos..]
}

/// `text` with the word for the reader in the place of each mark.
pub(super) fn read_marks(text: &str) -> String {
    WORDS.iter().fold(text.to_string(), |t, (mark, word)| t.replace(*mark, word))
}

/// The places of all names in the order of the text. Names that overlap are one place with the
/// mark of the longest.
fn places(text: &str, names: &[Name]) -> Vec<(Range<usize>, char)> {
    let lower = lower_same_len(text);
    let mut found: Vec<(Range<usize>, char)> = Vec::new();
    for (name, mark) in names {
        found.extend(whole_words(text, &lower, name).into_iter().filter_map(|m| Some((outside_address(text, m)?, *mark))));
    }
    found.sort_by_key(|(r, _)| (r.start, Reverse(r.end)));
    let mut out: Vec<(Range<usize>, char)> = Vec::new();
    for (r, mark) in found {
        match out.last_mut().filter(|(last, _)| r.start < last.end) {
            Some((last, last_mark)) => {
                if r.len() > last.len() {
                    *last_mark = mark;
                }
                last.end = last.end.max(r.end);
            }
            None => out.push((r, mark)),
        }
    }
    out
}

/// The place to hide for the name at `m`: `None` when it is a part of an address or a MAC, which
/// the masker hides as a whole; with that address when only a part of the name is in it (a network
/// `Net 10` in `Net 10.0.0.1`).
fn outside_address(text: &str, m: Range<usize>) -> Option<Range<usize>> {
    let part = |c: &char| c.is_ascii_hexdigit() || matches!(c, ':' | '.' | '-' | '/' | '%');
    // Each of these characters is one byte.
    let start = m.start - text[..m.start].chars().rev().take(MAX_ADDRESS).take_while(part).count();
    let end = m.end + text[m.end..].chars().take(MAX_ADDRESS).take_while(part).count();
    let run = &text[start..end];
    let masked = mask_text(run, Audience::Guest);
    if (start..end) == m || masked == run {
        return Some(m);
    }
    // The masker does not need `r`: the rest of the run is masked the same without it.
    let apart = |r: Range<usize>| {
        let probed = format!("{}{PROBE}{}", &text[start..r.start], &text[r.end..end]);
        mask_text(&probed, Audience::Guest).replace(PROBE, &text[r]) == masked
    };
    let char_len = |c: Option<char>| c.map_or(0, char::len_utf8);
    let first = m.start..m.start + char_len(text[m.clone()].chars().next());
    let last = m.end - char_len(text[m.clone()].chars().next_back())..m.end;
    if apart(m.clone()) { Some(m) } else { (apart(first) || apart(last)).then_some(start..end) }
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
