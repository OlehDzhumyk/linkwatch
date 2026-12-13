//! The words of `check` in English and Ukrainian (task 0479). Each text of a check item is one
//! [`Text`] in a table of `text/*.rs`: the English and the Ukrainian words side by side, with the
//! same `{name}` slots. A check builds a [`Phrase`] (a text and its values); the printer picks the
//! language. A check never holds words of its own and never asks for the language.

use std::fmt::Display;

/// The language of the `check` output. The CLI maps `--lang` (the type of `support-report --lang`)
/// to it; English is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Uk,
}

/// One text and its code (the name in the table). `same`: a technical name (a sysctl key, a
/// program) that has the same words in both languages.
#[derive(Debug, PartialEq, Eq)]
pub struct Text {
    pub code: &'static str,
    pub en: &'static str,
    pub uk: &'static str,
    pub same: bool,
}

/// Declares the texts of one table and, for the tests, the list `ALL` of them.
/// `NAME: "english" => "українською";`, or `=> same;` for a technical name.
macro_rules! texts {
    ($($(#[$m:meta])* $name:ident: $en:literal => $uk:tt;)*) => {
        $($(#[$m])* pub(crate) static $name: $crate::text::Text = texts!(@one $name, $en, $uk);)*
        /// Every text of this table.
        #[cfg(test)]
        pub(crate) static ALL: &[&$crate::text::Text] = &[$(&$name),*];
    };
    (@one $name:ident, $en:literal, same) => {
        $crate::text::Text { code: stringify!($name), en: $en, uk: $en, same: true }
    };
    (@one $name:ident, $en:literal, $uk:literal) => {
        $crate::text::Text { code: stringify!($name), en: $en, uk: $uk, same: false }
    };
}

pub(crate) mod alerts;
pub(crate) mod host;
pub(crate) mod local;
pub(crate) mod net;
pub(crate) mod report;
pub(crate) mod rules;
pub(crate) mod wifi;

/// Every table, for the tests.
#[cfg(test)]
pub(crate) fn all() -> impl Iterator<Item = &'static Text> {
    [alerts::ALL, host::ALL, local::ALL, net::ALL, report::ALL, wifi::ALL].into_iter().flatten().copied()
}

/// A text with its values. A value is a fact (a number, a name, an error of the OS) or another
/// phrase, which the same language renders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrase {
    text: &'static Text,
    args: Vec<(&'static str, Arg)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Arg {
    Value(String),
    Phrase(Phrase),
    /// Phrases joined by a separator.
    List(Vec<Phrase>, &'static str),
}

impl Text {
    /// The phrase of a text without slots.
    pub(crate) fn p(&'static self) -> Phrase {
        Phrase { text: self, args: Vec::new() }
    }

    pub(crate) fn arg(&'static self, key: &'static str, value: impl Display) -> Phrase {
        self.p().arg(key, value)
    }

    pub(crate) fn sub(&'static self, key: &'static str, phrase: Phrase) -> Phrase {
        self.p().sub(key, phrase)
    }

    pub(crate) fn words(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::En => self.en,
            Lang::Uk => self.uk,
        }
    }
}

impl Phrase {
    pub(crate) fn arg(mut self, key: &'static str, value: impl Display) -> Self {
        self.args.push((key, Arg::Value(value.to_string())));
        self
    }

    pub(crate) fn sub(mut self, key: &'static str, phrase: Phrase) -> Self {
        self.args.push((key, Arg::Phrase(phrase)));
        self
    }

    pub(crate) fn list(mut self, key: &'static str, phrases: Vec<Phrase>, separator: &'static str) -> Self {
        self.args.push((key, Arg::List(phrases, separator)));
        self
    }

    pub fn render(&self, lang: Lang) -> String {
        let value = |key: &str| {
            self.args.iter().find(|(k, _)| *k == key).map(|(_, a)| match a {
                Arg::Value(v) => v.clone(),
                Arg::Phrase(p) => p.render(lang),
                Arg::List(list, separator) => list.iter().map(|p| p.render(lang)).collect::<Vec<_>>().join(separator),
            })
        };
        fill(self.text.code, self.text.words(lang), &value)
    }
}

/// The name in a `{name}` slot at the start of `s` (after its `{`), and the length of the slot.
fn slot(s: &str) -> Option<(&str, usize)> {
    let end = s.find('}')?;
    let key = &s[..end];
    let ok = !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    ok.then_some((key, end + 1))
}

/// The template with each slot filled. Other braces stay as they are (a netplan example has them).
fn fill(code: &str, template: &str, value: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        match slot(after) {
            Some((key, len)) => {
                let v = value(key);
                debug_assert!(v.is_some(), "text {code}: no value for {{{key}}}");
                out.push_str(&v.unwrap_or_default());
                rest = &after[len..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The slot names of a template, sorted, for the tests.
#[cfg(test)]
pub(crate) fn slots(template: &str) -> Vec<&str> {
    let mut out: Vec<&str> = template.match_indices('{').filter_map(|(at, _)| slot(&template[at + 1..]).map(|(k, _)| k)).collect();
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests;
