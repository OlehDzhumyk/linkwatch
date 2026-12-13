//! The Ukrainian text of a host push. It is the text of the web UI (`locale_uk.ts`, key `m.<code>`),
//! as in the support pack: the push, the pack and the page cannot say different things (task 0521).

use crate::model::Msg;
use std::collections::HashMap;
use std::sync::LazyLock;

static UK: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| parse(include_str!("../../../../src/web/ui/src/locale_uk.ts")));

/// The `"key": "value",` lines of a locale file.
fn parse(source: &'static str) -> HashMap<&'static str, String> {
    source
        .lines()
        .filter_map(|line| {
            let (key, value) = line.trim().strip_prefix('"')?.split_once("\": \"")?;
            let value = value.strip_suffix(',').unwrap_or(value).strip_suffix('"')?;
            Some((key, value.replace("\\\"", "\"").replace("\\\\", "\\")))
        })
        .collect()
}

/// `{name}` replaced by the argument of `m`; `None` when an argument is missing.
fn fill(template: &str, m: &Msg) -> Option<String> {
    let mut parts = template.split('{');
    let mut out = parts.next()?.to_string();
    for part in parts {
        let (name, rest) = part.split_once('}')?;
        out.push_str(m.args.get(name)?);
        out.push_str(rest);
    }
    Some(out)
}

/// The sentence of `m` in Ukrainian; a code without a key, or with a missing argument, keeps the English text.
pub(super) fn uk(m: &Msg) -> String {
    UK.get(format!("m.{}", m.code).as_str()).and_then(|t| fill(t, m)).unwrap_or_else(|| m.text.clone())
}
