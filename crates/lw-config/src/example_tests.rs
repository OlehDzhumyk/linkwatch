//! The commented example `examples/linkwatch.toml` is the one place a person reads every key.
//! Task 0519: each key of the 1.0 list (`testdata/compat/config-keys.txt`) has a line there, as
//! `key =` or `# key =`, in its table. The list is read from the file, not copied here, so a key
//! added to the list without an example line fails this test. `shipped_configs_are_valid` (in
//! `config/tests.rs`) already checks that the example loads.

use std::collections::BTreeSet;

const KEYS: &str = include_str!("../../../testdata/compat/config-keys.txt");
const EXAMPLE: &str = include_str!("../../../examples/linkwatch.toml");

/// `[a.b]` or `[[a]]` (also behind `# `) as a key prefix: `a.b`, `a[]`. `None` for any other line.
fn table_of(line: &str) -> Option<String> {
    let h = line.trim_start_matches('#').trim();
    let inner = h.strip_prefix("[[").and_then(|x| x.strip_suffix("]]"));
    if let Some(name) = inner {
        return Some(format!("{name}[]"));
    }
    let name = h.strip_prefix('[')?.strip_suffix(']')?;
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c == '.')).then(|| name.to_string())
}

/// `key` of a line `key = ...` or `# key = ...`. `None` for prose that has no ` = ` after a bare word.
fn key_of(line: &str) -> Option<&str> {
    let (key, _) = line.trim_start_matches('#').trim().split_once(" = ")?;
    (!key.is_empty() && key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')).then_some(key)
}

/// Dotted path of every key the example shows, set or commented.
fn shown() -> BTreeSet<String> {
    let (mut table, mut out) = (String::new(), BTreeSet::new());
    for line in EXAMPLE.lines() {
        if let Some(t) = table_of(line) {
            table = t;
        } else if let Some(k) = key_of(line) {
            out.insert(if table.is_empty() { k.to_string() } else { format!("{table}.{k}") });
        }
    }
    out
}

#[test]
fn example_config_shows_every_listed_key() {
    let shown = shown();
    let missing: Vec<_> = KEYS
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.contains(" = "))
        .filter(|k| !shown.contains(*k))
        .collect();
    assert!(missing.is_empty(), "examples/linkwatch.toml has no `key =` or `# key =` line (with a reason above it) for: {missing:#?}");
}
