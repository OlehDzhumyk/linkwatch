//! Message codes: a sentence that the CLI, files and every UI language can show the same way.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A translatable sentence: a stable code, its named values (already formatted), and the
/// English text. The web UI translates `code` with `args`; files and the CLI use `text`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Msg {
    pub code: String,
    pub args: BTreeMap<String, String>,
    pub text: String,
}

/// Builds a [`Msg`]: `msg!("code", "English {name} text", name = value, ...)`. Every value is
/// turned into a string once, so the English text and the UI translation show the same digits.
#[macro_export]
macro_rules! msg {
    ($code:literal, $fmt:literal $(, $k:ident = $v:expr)* $(,)?) => {{
        $(let $k: String = ($v).to_string();)*
        $crate::Msg {
            code: $code.to_string(),
            text: format!($fmt $(, $k = $k)*),
            args: [$((stringify!($k).to_string(), $k.clone())),*].into_iter().collect(),
        }
    }};
}

/// English texts of a list of messages (for the Markdown report and the CLI).
pub fn texts(m: &[Msg]) -> Vec<String> {
    m.iter().map(|x| x.text.clone()).collect()
}
