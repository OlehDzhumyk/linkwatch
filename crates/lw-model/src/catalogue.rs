//! The catalogue of the stored values (task 0864, table T1 in section 4.2 of docs/design/analysis-concept.md): one
//! [`Row`] for each path of `testdata/compat/session-fields.txt`. A row says what a value is, how a reader
//! compares it, and how the store says that nobody read it.
//!
//! This table is the state. The plan of what to collect next is docs/design/collection-inventory.md.
//!
//! Rules for a row:
//! - It has the full path of one field. No row covers a prefix or a pattern: a new field has no row until a person
//!   writes one, and the test names the field.
//! - Unit, base, scope, period and "not read" come from the doc comment or the code of the field, never from its name.
//!   When they do not say it, the row says `NotKnown`. A type without that value has no such row today: add it then.
//! - The code that writes the value decides, not its comment: read each place that writes the record.
//! - An older version did not write the later fields. That is true for each row, so no row says it. [`NotRead::OldValue`]
//!   is for an older version that wrote a value which this version does not write.
//!
//! The table changes no stored data: nothing in the program reads it yet.

mod channel_load;
mod counters;
mod event_link;
mod event_path;
mod event_run;
mod host;
mod meta;
mod sample;
mod scan;
#[cfg(test)]
mod tests;
mod wifi;

/// All rows, one list for each record or part of a record.
pub const PARTS: &[&[Row]] = &[
    channel_load::ROWS,
    counters::ROWS,
    counters::PACKETS,
    event_link::KERNEL_ROWS,
    event_link::LINK_ROWS,
    event_link::WIFI_ROWS,
    event_path::NETWORK_ROWS,
    event_path::PROBE_ROWS,
    event_path::ROUTER_ROWS,
    event_run::RUN_ROWS,
    event_run::STORE_ROWS,
    host::HOST_ROWS,
    host::LAN,
    host::ROUTER,
    host::SPEED,
    meta::LINE_ROWS,
    meta::META_ROWS,
    sample::ROWS,
    scan::ROWS,
    wifi::ROWS,
];

/// All rows.
pub fn rows() -> impl Iterator<Item = &'static Row> {
    PARTS.iter().copied().flatten()
}

/// The row of a path as `session-fields.txt` writes it.
#[must_use]
pub fn row_of(path: &str) -> Option<&'static Row> {
    rows().find(|r| r.path == path)
}

/// One stored value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// Record and field, as `testdata/compat/session-fields.txt` writes them.
    pub path: &'static str,
    pub kind: Kind,
    pub unit: Unit,
    pub base: Base,
    /// Each form in which the store says "not read" for this value, and each other meaning of an absent value. Never
    /// empty: [`NotRead::Never`] says that there is no such form.
    pub not_read: &'static [NotRead],
    pub first_reader: FirstReader,
    pub source: Source,
}

/// What the values of one read have in common.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub scope: Scope,
    pub period: Period,
    /// The code that reads the value, as `crate: file`.
    pub reader: &'static str,
    pub platforms: Platforms,
    pub time: TimeOf,
}

const fn row(
    path: &'static str,
    kind: Kind,
    unit: Unit,
    base: Base,
    not_read: &'static [NotRead],
    first_reader: FirstReader,
    source: &Source,
) -> Row {
    Row { path, kind, unit, base, not_read, first_reader, source: *source }
}

/// How two lines of the value are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A number that grows from a start. The use is a difference or a share of a [`Base`].
    Counter(Since),
    /// A state or a measured value at the time of the read.
    Level(Hold),
    /// A fact about one thing that happened.
    Event,
    /// The result of a packet that linkwatch sent.
    Probe,
    /// The name of the thing that the other values of the line belong to, as `iface`.
    Key,
    /// A record or an object with fields of their own. It has no value itself.
    Group,
    /// A list. Its entries have rows of their own (`[]`), or it is a list of plain values with the unit of the row.
    List,
    /// A map from a name to a value (`{}`).
    Map,
    /// A field that each line has (`line.*`), or the name of the variant.
    Envelope,
    /// A field of `meta.json`: a fact about the session, not a measurement.
    Meta,
    /// The sign of life of linkwatch: the record `heartbeat` and the heartbeat file.
    Heartbeat,
}

/// The start of a counter. Two counters with a different start are different things: do not compare one with the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Since {
    /// A total since the Wi-Fi association. A new association starts it again.
    Association,
    /// A total since the kernel made the interface. A USB adapter that is plugged in again, or a reset of the driver, starts
    /// it again.
    InterfaceStart,
    /// The change since the read before: the subtraction is done.
    ReadBefore,
    /// The count of one bounded thing: one test, one trace, one event.
    ThisTask,
    /// Another start. The text says which.
    Other(&'static str),
    /// A total, and nothing says since when.
    NotKnown,
}

/// How long a level is true after its read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hold {
    /// Until the next read, one [`Period`] later. No record stores a change between two reads.
    NextRead,
    /// Until the next event of the same kind with the same keys, at the latest to the end of the run: a new run may not write
    /// its first state. Only for a value that its writer compares before it writes, so that a change of this value alone
    /// gives an event. A value that is written only together with another change is a [`Kind::Event`], and a comment at its
    /// row says so.
    NextChange,
    /// For the run: it is written one time, and no later line corrects it.
    Run,
    /// It describes the time from the read before to this one, not the time after.
    PeriodBefore,
}

/// The unit of the stored number or text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    /// A group, a list or a map of rows: no value of its own.
    None,
    /// true or false.
    YesNo,
    /// One word that linkwatch chooses, as a state or an error code.
    Word,
    /// Free text, or a text as another program gave it.
    Text,
    /// The name of an interface, a program, a version or another thing.
    Name,
    /// A MAC or IP address or a subnet.
    Address,
    /// A hash that shows only "same" or "not the same".
    Hash,
    /// A date with time, or a date.
    Time,
    /// The config of the user, as JSON.
    Json,
    /// How many. The doc comment of the field says of what.
    Count,
    /// A number that names a thing or a place in a list, as a channel or an MCS.
    Number,
    /// Bits with a meaning each.
    Flags,
    Percent,
    /// 255 is 100 %.
    PartOf255,
    Dbm,
    Mhz,
    Khz,
    MbitPerSecond,
    PacketsPerSecond,
    Nanoseconds,
    Microseconds,
    Milliseconds,
    Seconds,
    Days,
    Bytes,
    /// 1024 bytes.
    Kibibytes,
    /// 1024 * 1024 bytes.
    Mebibytes,
    /// Memory pages of the kernel. The size of a page is not stored.
    Pages,
    Celsius,
    /// The length of a network prefix.
    PrefixBits,
    /// Programs that run or wait, as the kernel averages them.
    LoadAverage,
}

/// The counter that makes the value a share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Base {
    /// The value is no part of another one.
    None,
    /// The path of the base.
    Field(&'static str),
    /// The base is used in the reader and is not stored. The text says what it is.
    NotStored(&'static str),
    /// The code names no counter that makes the value a share. The field at this path has the time that the value covers.
    Time(&'static str),
    /// The code names no base and no time.
    NotKnown,
}

/// What the value describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    /// One monitored interface.
    Path,
    /// The measuring host, all programs.
    Host,
    /// The linkwatch process.
    Process,
    Router,
    /// The devices of the local subnet.
    Lan,
    /// One radio channel at the place of the host.
    Channel,
    /// One network of a scan.
    AccessPoint,
    /// One run of the process.
    Run,
    Session,
    /// One line of a stream.
    Line,
    NotKnown,
}

/// When the value is read or written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Period {
    /// The value of this config key, as `intervals.wifi_s`. The evidence level `deep` can make it shorter.
    Config(&'static str),
    /// A fixed number of seconds.
    Seconds(u32),
    /// Another rule. The text says it.
    Rule(&'static str),
    /// At a fixed time and only when something changed. The number is the seconds between two looks.
    ChangeLook(u32),
    /// When it happens.
    OnEvent,
    /// One time for each run.
    RunStart,
    /// One time for each session, with later corrections.
    Session,
    /// With each line of any record.
    EachLine,
    NotKnown,
}

/// Each form in which the store says that nobody read a value, or that it has none. A closed list of the forms that
/// exist: a collector uses one of them. A new form needs a decision, not a new line here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotRead {
    /// There is no such form: each line of the record has the value.
    Never,
    /// The whole line is absent: the reader was off, not due, or failed.
    NoLine,
    /// The field is absent because the read failed, or the source or the driver does not give it. The two are not told
    /// apart in the line.
    Absent,
    /// The field is there with `null`.
    Null,
    /// The group around the field is absent: the read of the whole group failed, was not due, or has no source.
    NoGroup,
    /// The field or the group is absent because this line comes from a round that does not read it.
    NotDue,
    /// The field is absent, or the group is empty, and `counters.not_seen` has its name, the name of its source, or
    /// `read_timeout`: no source of the line was read.
    NotSeenName,
    /// The field is absent and another field of the same line has the cause. The text is the path of that field.
    CauseIn(&'static str),
    /// The field is absent and an event `reader_state` says that its reader does not work.
    ReaderState,
    /// The field is absent because there is no earlier read to compare with, or the counter started again between the two.
    NoComparison,
    /// The field is absent because the value did not change since the line before. This is a value, not "not read".
    AbsentUnchanged,
    /// 0 in the first line of a run is no result: the comparison starts there. That line has no `secs`.
    FirstIsZero,
    /// `false` is not written, so an absent field is false or not read.
    AbsentFalse,
    /// 0 is not written, so an absent field is 0 or not read.
    AbsentZero,
    /// 0 or `false` is written for a read that failed or was not possible, so a real 0 or `false` looks the same.
    ZeroWritten,
    /// A fixed word or number is written for a value that was not read. The text is that word or number; an empty text is
    /// an empty word.
    Placeholder(&'static str),
    /// An empty list or map is not written, or an empty one is written also for a failed read: "none" and "not read" look
    /// the same.
    EmptyList,
    /// The field is absent because the thing does not exist or does not apply here, as a gateway on a link that has
    /// none. For an event: it did not happen. This is an answer, not "not read".
    NothingThere,
    /// A set in the session names the value as not given by the platform: `signals.missing`.
    SignalSet,
    /// An event of the same listener says that messages were lost: the event can be missing.
    LostMark,
    /// An older version wrote a value for "not known". The text says which.
    OldValue(&'static str),
}

/// The platforms that have a reader for the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platforms {
    /// linkwatch itself makes the value, or its reader works on each platform.
    All,
    Linux,
}

/// What the time of the line (`line.ts`) is for this value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeOf {
    /// The time when it happened.
    Event,
    /// The time when it was read or noticed. What happened can be older by one period, or by the ticks that linkwatch waits
    /// until a change is sure.
    Read,
    /// The time when it was noticed. The text is the field with the time of the event, or with the earliest time of it.
    ReadEventIn(&'static str),
    /// The time when linkwatch read the message that the source sent when it happened. Nobody asked for it in a period.
    Heard,
    /// The value has no line time: it is a file of its own.
    NoLine,
    NotKnown,
}

/// The first analysis code that reads the stored value. The web, the bundle, a redaction or another display is no reader.
/// Code that takes the live value in the run, before or beside the store, is no reader too: `lw-security` does so with
/// each scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FirstReader {
    /// `crate: file`.
    Code(&'static str),
    CollectedOnly,
}
