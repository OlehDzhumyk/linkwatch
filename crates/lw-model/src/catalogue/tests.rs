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

/// The paths that a row names: its base, the cause of an absent value, the time of the event.
fn named_paths(r: &Row) -> Vec<&'static str> {
    let base = match r.base {
        Base::Field(path) | Base::Time(path) => Some(path),
        Base::None | Base::NotStored(_) | Base::NotKnown => None,
    };
    let causes = r.not_read.iter().filter_map(|n| if let NotRead::CauseIn(path) = n { Some(*path) } else { None });
    let time = if let TimeOf::ReadEventIn(path) = r.source.time { Some(path) } else { None };
    base.into_iter().chain(causes).chain(time).collect()
}

/// A renamed field cannot leave a row that points at nothing.
#[test]
fn each_path_that_a_row_names_is_a_stored_path() {
    let gone: Vec<_> = rows()
        .flat_map(|r| named_paths(r).into_iter().map(move |path| (r.path, path)))
        .filter(|(_, path)| row_of(path).is_none())
        .collect();
    assert!(gone.is_empty(), "{gone:?}");
}

/// Each row says how "not read" looks, `Never` stands alone, and a group has no unit.
#[test]
fn a_row_does_not_contradict_itself() {
    for r in rows() {
        assert!(!r.not_read.is_empty(), "{}: no form of \"not read\"", r.path);
        assert!(r.not_read.len() == 1 || !r.not_read.contains(&NotRead::Never), "{}: never, and also {:?}", r.path, r.not_read);
        assert!(r.kind != Kind::Group || r.unit == Unit::None, "{}: a group with the unit {:?}", r.path, r.unit);
        let counts = matches!(r.kind, Kind::Counter(_) | Kind::Level(_) | Kind::Key);
        assert!(!counts || r.unit != Unit::None, "{}: a value without a unit", r.path);
    }
}
