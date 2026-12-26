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

/// The groups around the field of a path. The record itself and the kind of an event are not in it: without them there is
/// no line.
fn groups_around(path: &str) -> impl Iterator<Item = &'static Row> {
    let whole = if path.starts_with("event.") { 2 } else { 1 };
    let ends = path.match_indices('.').map(|(at, _)| at).skip(whole);
    ends.filter_map(|at| row_of(path[..at].trim_end_matches("[]")))
}

/// Each row says how "not read" looks, `Never` stands alone, a group has no unit, and a share is no change to add up.
#[test]
fn a_row_does_not_contradict_itself() {
    for r in rows() {
        assert!(!r.not_read.is_empty(), "{}: no form of \"not read\"", r.path);
        assert!(r.not_read.len() == 1 || !r.not_read.contains(&NotRead::Never), "{}: never, and also {:?}", r.path, r.not_read);
        assert!(r.kind != Kind::Group || r.unit == Unit::None, "{}: a group with the unit {:?}", r.path, r.unit);
        let counts = matches!(r.kind, Kind::Counter(_) | Kind::Level(_) | Kind::Key);
        assert!(!counts || r.unit != Unit::None, "{}: a value without a unit", r.path);
        assert!(!matches!(r.kind, Kind::Counter(_)) || r.unit != Unit::Percent, "{}: a percent is no counter", r.path);
        let optional_group = groups_around(r.path).any(|g| g.not_read != [NotRead::Never]);
        assert!(optional_group || !r.not_read.contains(&NotRead::NoGroup), "{}: the group around it is always there", r.path);
    }
}

/// A form that says "the field is absent".
fn is_absent(form: NotRead) -> bool {
    use NotRead::*;
    match form {
        Absent | NotDue | NotSeenName | CauseIn(_) | ReaderState | NoComparison | AbsentUnchanged | AbsentFalse | AbsentZero
        | NothingThere | SignalSet => true,
        Never | NoLine | Null | NoGroup | FirstIsZero | ZeroWritten | Placeholder(_) | EmptyList | LostMark | OldValue(_) => false,
    }
}

/// The fields that `T` always writes: those of its default value, because each rule that leaves a field out leaves out the
/// default.
fn always_written<T: Default + serde::Serialize>(at: &str) -> Vec<String> {
    let value = serde_json::to_value(T::default()).unwrap();
    value.as_object().unwrap().keys().map(|field| format!("{at}.{field}")).collect()
}

/// The code of a type can prove that a field is never absent. A group or a list that is there can be empty, so it is left out.
#[test]
fn a_field_that_is_always_written_is_never_absent() {
    use crate::{ProbeResult, model::*};
    let written = [
        always_written::<LinkState>("sample.link"),
        always_written::<LinkState>("event.link_change.from"),
        always_written::<LinkState>("event.link_change.to"),
        always_written::<ProbeResult>("sample.gw"),
        always_written::<ProbeResult>("sample.dns"),
        always_written::<MultiResult>("sample.net"),
        always_written::<MultiResult>("sample.tcp"),
        always_written::<WifiStation>("wifi"),
        always_written::<SurveyEntry>("survey.entries[]"),
        always_written::<ChannelLoad>("channel_load"),
        always_written::<ScanReport>("scan"),
        always_written::<ScanBss>("scan.bss[]"),
        always_written::<SpeedResult>("speed"),
        always_written::<SpeedTcp>("speed.tcp"),
        always_written::<HostSample>("host"),
        always_written::<RouterSample>("router"),
        always_written::<LanSample>("lan"),
        always_written::<RunCounters>("counters"),
        always_written::<LinkCounters>("counters.links[]"),
        always_written::<HostCounters>("counters.host"),
    ]
    .concat();
    for path in &written {
        let r = row_of(path).unwrap_or_else(|| panic!("{path}: no row"));
        let value = !matches!(r.kind, Kind::Group | Kind::List | Kind::Map);
        let absent: Vec<_> = r.not_read.iter().filter(|form| value && is_absent(**form)).collect();
        assert!(absent.is_empty(), "{path}: always written, but the row says {absent:?}");
    }
}
