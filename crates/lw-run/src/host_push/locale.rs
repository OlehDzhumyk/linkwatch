//! The Ukrainian text of a host push. It is the text of the web UI (`locale_uk.ts`, key `m.<code>`),
//! as in the support pack: the push, the pack and the page cannot say different things (task 0521).

use crate::model::Msg;
use lw_core::locale;

/// The sentence of `m` in Ukrainian; a code without a key, or with a missing argument, keeps the English text.
pub(super) fn uk(m: &Msg) -> String {
    let filled = locale::uk(&format!("m.{}", m.code)).and_then(|t| locale::fill(t, |name| m.args.get(name).cloned()));
    filled.unwrap_or_else(|| m.text.clone())
}
