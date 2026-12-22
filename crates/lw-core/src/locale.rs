//! The Ukrainian texts of the web UI (`locale_uk.ts`), read at compile time: the headline
//! (`verdict::text`), the outage alert and the support pack take their words from the same file as
//! the page, so no surface can say a different thing (task 0295).

use std::collections::HashMap;
use std::sync::LazyLock;

static UK: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| parse(include_str!("../../../src/web/ui/src/locale_uk.ts")));

/// The `"key": "value",` lines of a locale file.
pub fn parse(source: &'static str) -> HashMap<&'static str, String> {
    source
        .lines()
        .filter_map(|line| {
            let (key, value) = line.trim().strip_prefix('"')?.split_once("\": \"")?;
            let value = value.strip_suffix(',').unwrap_or(value).strip_suffix('"')?;
            Some((key, value.replace("\\\"", "\"").replace("\\\\", "\\")))
        })
        .collect()
}

/// The Ukrainian text of a key (`vc.line`, `m.f_iface`); `None` for a key without one.
pub fn uk(key: &str) -> Option<&'static str> {
    UK.get(key).map(String::as_str)
}

/// `{name}` replaced by the argument; `None` when an argument is missing.
pub fn fill(template: &str, arg: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut parts = template.split('{');
    let mut out = parts.next()?.to_string();
    for part in parts {
        let (name, rest) = part.split_once('}')?;
        out.push_str(&arg(name)?);
        out.push_str(rest);
    }
    Some(out)
}
