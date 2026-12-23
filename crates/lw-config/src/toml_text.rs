//! The one rule for the text of a TOML error: configuration errors name the line, the key and a
//! fixed text. The key is one that the program knows.

use toml::de::DeTable;

/// What a file format adds to the rule.
pub(crate) struct Format {
    /// The keys that the program knows. An error names only these.
    pub keys: &'static [&'static str],
    /// The text for an unknown key. `None`: the error lists the keys of that table.
    pub unknown: Option<&'static str>,
    /// The text for an absent key. `None`: the error names the key.
    pub missing: Option<&'static str>,
}

/// The class of a TOML error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    UnknownKey,
    MissingKey,
    DuplicateKey,
    Other,
}

/// The class of the error with the parser text `msg`.
pub(crate) fn fault(msg: &str) -> Fault {
    if msg.starts_with("unknown field") {
        Fault::UnknownKey
    } else if msg.starts_with("missing field") {
        Fault::MissingKey
    } else if msg.starts_with("duplicate") {
        Fault::DuplicateKey
    } else {
        Fault::Other
    }
}

/// The error text: `line N, key K: <fixed text>`. `start` is the byte position in `text`; without
/// it the result is the fixed text only.
pub(crate) fn describe(text: &str, start: Option<usize>, msg: &str, format: &Format) -> String {
    let what = fixed_text(msg, format);
    let Some(start) = start else { return what };
    let line = line_no(text, start);
    let key = known_key(text.lines().nth(line - 1).unwrap_or_default(), format.keys);
    match key.filter(|_| !in_multi_line_text(text, line)) {
        Some(key) => format!("line {line}, key {key}: {what}"),
        None => format!("line {line}: {what}"),
    }
}

/// The line of the byte `start`, counted from 1. A position at the end of the file is on the last line.
pub(crate) fn line_no(text: &str, start: usize) -> usize {
    let end = start.min(text.len().saturating_sub(1));
    text.bytes().take(end).filter(|b| *b == b'\n').count() + 1
}

/// True when `line` starts inside a multi-line text: its start is then no key.
fn in_multi_line_text(text: &str, line: usize) -> bool {
    let before: String = text.split_inclusive('\n').take(line - 1).collect();
    ["\"\"\"", "'''"].iter().any(|quotes| before.matches(quotes).count() % 2 == 1)
}

/// The key or the table name at the start of `line`, only when the program knows each part of it.
fn known_key(line: &str, keys: &[&str]) -> Option<String> {
    let line = line.trim_start();
    let name = match line.strip_prefix('[') {
        Some(header) => header.trim_start_matches('[').split_once(']')?.0,
        None => line.split_once('=')?.0,
    };
    let parts: Vec<&str> = name.split('.').map(|p| keys.iter().copied().find(|k| *k == p.trim())).collect::<Option<_>>()?;
    Some(parts.join("."))
}

fn fixed_text(msg: &str, format: &Format) -> String {
    match fault(msg) {
        Fault::UnknownKey => format.unknown.map_or_else(
            || {
                let known: Vec<String> = permitted(msg).into_iter().filter(|k| format.keys.contains(&k.as_str())).collect();
                format!("unknown key; the keys of this table are {}", known.join(", "))
            },
            String::from,
        ),
        Fault::MissingKey => format.missing.map_or_else(
            || match format.keys.iter().find(|k| msg == format!("missing field `{k}`")) {
                Some(key) => format!("the key {key} is missing"),
                None => "a key is missing".into(),
            },
            String::from,
        ),
        Fault::DuplicateKey => "duplicate key: this key or table is in the file two times".into(),
        Fault::Other => value_text(msg),
    }
}

/// The names that serde lists after the last ", expected ": the keys of a table or the values of an
/// enum. They come from the program.
fn permitted(msg: &str) -> Vec<String> {
    let tail = msg.rsplit_once(", expected ").map_or("", |(_, t)| t);
    tail.split('`').skip(1).step_by(2).map(String::from).collect()
}

/// The fixed text for a wrong value or a text that is not TOML.
fn value_text(msg: &str) -> String {
    let expected = msg.rsplit_once(", expected ").map_or("", |(_, t)| t);
    if msg == crate::evidence::DEEP_REFUSED {
        return msg.into();
    }
    if msg.starts_with("unknown variant") {
        return format!("the value is not permitted; the permitted values are {}", permitted(msg).join(", "));
    }
    if msg.starts_with("invalid value") {
        return format!("the value is outside its limits; it must be {}", type_text(expected));
    }
    // An integer of more than 64 bits.
    if msg.starts_with("invalid type: integer") && msg.contains("128, expected ") {
        return "the value is outside its limits: the number is too large".into();
    }
    if msg.starts_with("invalid type") || msg == "wanted string or table" {
        return format!("wrong type of value; it must be {}", type_text(expected));
    }
    address_text(msg).unwrap_or_else(|| syntax_text(msg, expected)).into()
}

/// The type names of serde in the words of the reader.
fn type_text(expected: &str) -> &'static str {
    match expected {
        "a boolean" => "true or false, without quotes",
        "u8" => "a whole number from 0 to 255, without quotes",
        "u32" => "a whole number from 0 to 4294967295, without quotes",
        "u64" | "usize" => "a whole number, 0 or more, without quotes",
        "f32" | "f64" => "a number, without quotes",
        "a sequence" => "a list in [ ]",
        // An enum gives "string only" or no name.
        "a string" | "path string" | "string only" | "" => "a text in quotes",
        t if t.ends_with(" address") => "a text in quotes",
        t if t.starts_with("struct ") => "a table",
        _ => "of the type that the example configuration shows",
    }
}

fn address_text(msg: &str) -> Option<&'static str> {
    Some(match msg {
        "invalid IP address syntax" => "the value is not an IP address",
        "invalid IPv4 address syntax" => "the value is not an IPv4 address",
        "invalid IPv6 address syntax" => "the value is not an IPv6 address",
        "invalid socket address syntax" => "the value is not an IP address with a port (address:port)",
        "invalid IPv6 socket address syntax" => "the value is not an IPv6 address with a port ([address]:port)",
        _ => return None,
    })
}

fn syntax_text(msg: &str, expected: &str) -> &'static str {
    let starts = |list: &[&str]| list.iter().any(|p| msg.starts_with(p));
    if starts(&["invalid basic string", "invalid literal string", "invalid multi-line"]) {
        return if matches!(expected, "`\"`" | "`'`") {
            "the closing quote is missing"
        } else {
            "a character between the quotes is not permitted"
        };
    }
    if starts(&["string values must be quoted", "invalid boolean", "missing opening quote"]) {
        "the value is not valid: a text must be in quotes, true and false have no quotes"
    } else if starts(&["missing escaped value", "too few unicode"]) {
        "a \\ in the text is not valid: write \\\\, or put the text in single quotes"
    } else if starts(&["key with no value", "missing value"]) {
        "a key must have = and a value on the same line"
    } else if starts(&["unexpected key or value"]) {
        "there is text after the end of the value or the table name"
    } else if starts(&["unclosed"]) {
        "a closing bracket is missing"
    } else {
        "not valid TOML: check the quotes, the brackets and the = sign"
    }
}

/// The byte position of the dotted `path` (`web.token`, `interfaces[1].name`) in `text`, or of its
/// nearest table that is in the file.
pub(crate) fn locate(text: &str, path: &str) -> Option<usize> {
    let root = DeTable::parse(text).ok()?;
    let (mut table, mut at) = (Some(root.get_ref()), None);
    for part in path.split('.') {
        let (name, index) = match part.strip_suffix(']').and_then(|p| p.split_once('[')) {
            Some((name, i)) => (name, i.parse::<usize>().ok()),
            None => (part, None),
        };
        let Some((key, value)) = table.and_then(|t| t.iter().find(|(k, _)| k.get_ref().as_ref() == name)) else { break };
        at = Some(key.span().start);
        let item = index.and_then(|i| value.get_ref().get(i));
        if let Some(item) = item {
            at = Some(item.span().start);
        }
        table = item.unwrap_or(value).get_ref().as_table();
    }
    at
}

/// The position of a serde error `e` that has none, because the program changed the table before
/// it read it. `typed` is the error of the same read straight from the text; its position counts
/// only when it has the same fixed text. Else the path of keys that `e` holds gives the position.
pub(crate) fn position(
    text: &str,
    e: &toml::de::Error,
    typed: Option<&toml::de::Error>,
    path: Option<&str>,
    format: &Format,
) -> Option<usize> {
    let what = fixed_text(e.message(), format);
    if let Some(t) = typed.filter(|t| fixed_text(t.message(), format) == what) {
        return t.span().map(|s| s.start);
    }
    let shown = e.to_string();
    let own = shown.trim_end().rsplit_once("\nin `").and_then(|(_, p)| p.strip_suffix('`'));
    locate(text, path.or(own)?)
}
