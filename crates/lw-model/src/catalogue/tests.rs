use super::*;
use std::collections::BTreeMap;

/// The paths of the stored formats. `session_fields_change_only_by_adding` in lw-store ties the file to the serializer.
const SESSION_FIELDS: &str = include_str!("../../../../testdata/compat/session-fields.txt");

/// A difference between the stored paths and the rows: a path with no row, a row with no path, a double row.
fn differences<'a>(fields: &'a str, rows: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut count: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for path in fields.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        count.entry(path).or_default().0 += 1;
    }
    for path in rows {
        count.entry(path).or_default().1 += 1;
    }
    let text = |(path, n): (&str, (u32, u32))| match n {
        (1, 1) => None,
        (_, 0) => Some(format!("{path}: no row in crates/lw-model/src/catalogue")),
        (0, _) => Some(format!("{path}: a row, but no path in testdata/compat/session-fields.txt")),
        (paths, rows) => Some(format!("{path}: {rows} rows and {paths} paths, want one of each")),
    };
    count.into_iter().filter_map(text).collect()
}

#[test]
fn each_stored_path_has_exactly_one_row() {
    let wrong = differences(SESSION_FIELDS, rows().map(|r| r.path));
    assert!(wrong.is_empty(), "{} differences:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_missing_an_extra_and_a_double_row_are_named() {
    let rows = ["counters", "counters.host", "counters.host", "counters.gone"];
    let wrong = differences("# text\ncounters\ncounters.host\ncounters.host.new_value\n", rows.into_iter());
    assert_eq!(wrong.len(), 3, "{wrong:?}");
    for (line, path) in wrong.iter().zip(["counters.gone: a row", "counters.host: 2 rows", "counters.host.new_value: no row"]) {
        assert!(line.starts_with(path), "{line}");
    }
}
