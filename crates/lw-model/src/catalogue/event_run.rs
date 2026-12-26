//! The events that linkwatch makes about its own run, its host and its store (`crates/lw-model/src/model/event_kind.rs`).
//! The events of the kernel and of the links are in `event_link.rs`, those about the way to the internet in `event_path.rs`.

use super::{Base as B, FirstReader as F, Kind as K, NotRead as N, Unit as U, *};

/// The source of an event about the run itself: the line time is the time when it happened.
const RUN: Source = Source {
    scope: Scope::Run,
    period: Period::RunStart,
    reader: "lw-run: session_run.rs",
    platforms: Platforms::All,
    time: TimeOf::Event,
};
const STOP: Source = Source { period: Period::OnEvent, ..RUN };
/// The store finds `gap_s` and `prev_boot_id` in the files of the run before.
const GAP: Source = Source { reader: "lw-store: restart_clock.rs, gap_s", ..RUN };
const BOOT: Source = Source { reader: "lw-store: recover.rs, latest_heartbeat", ..RUN };
const READY: Source = Source { period: Period::Rule("at the start of a run, and after each later start check"), ..RUN };
/// A new state or verdict must hold for some ticks (the debounce of the config) before the event is written.
const STATE: Source = Source { scope: Scope::Path, period: Period::OnEvent, reader: "lw-run: tick/paths.rs", time: TimeOf::Read, ..RUN };
const VERDICT: Source =
    Source { scope: Scope::Host, period: Period::OnEvent, reader: "lw-run: tick.rs, emit_verdict_change", time: TimeOf::Read, ..RUN };
/// The next tick finds the sleep or the step.
const CLOCK: Source =
    Source { scope: Scope::Host, period: Period::OnEvent, reader: "lw-run: tick/timing.rs, start", time: TimeOf::Read, ..RUN };
const DROPS: Source =
    Source { scope: Scope::Process, period: Period::OnEvent, reader: "lw-store: writer/disk_window.rs", time: TimeOf::Read, ..RUN };
const DISK: Source = Source { scope: Scope::Host, period: Period::ChangeLook(10), ..DROPS };
const TASK: Source = Source { scope: Scope::Process, period: Period::OnEvent, reader: "lw-run: supervisor.rs", ..RUN };
/// Many parts of linkwatch write one: the ISP hop, the config, the clock of the store, a host alert that ended.
const NOTE: Source = Source {
    scope: Scope::NotKnown,
    period: Period::OnEvent,
    reader: "lw-run: background.rs, observer.rs, session_run.rs, hot_add.rs; lw-store: writer/clock_step.rs; lw-sense: host/cleared.rs",
    time: TimeOf::Read,
    ..RUN
};
/// Many readers write one, each with its own period; `alert` names the kind. The line time is when linkwatch noticed it:
/// at once for a message of the kernel, up to one period later for the others.
const ALERT: Source = Source {
    scope: Scope::Host,
    period: Period::Rule(
        "by the kind: each intervals.host_s (CPU, memory, heat, power, VPN, clock sync, Wi-Fi power save), each tick (a new interface \
         index), each round of the Wi-Fi poll (a restart of the driver; the crash dumps at most each 2 s), when the kernel sends a \
         message, and with a journal entry",
    ),
    reader: "lw-sense: host.rs, host/edges.rs, link.rs, reset_watch.rs, sentinels/listener.rs, journal/facts.rs",
    platforms: Platforms::Linux,
    time: TimeOf::Read,
};
const PASS: Source = Source {
    scope: Scope::Host,
    period: Period::Rule(
        "at the start of a run, then each 3600 s, when the free space is low, and after a pass by age; only for a deletion or a change",
    ),
    reader: "lw-store: retention/mod.rs",
    ..RUN
};
const EVIDENCE: Source = Source { period: Period::ChangeLook(10), reader: "lw-run: level_task.rs", ..RUN };
/// A person writes it. The line comes later than the moment that the person means.
const MARK: Source =
    Source { period: Period::OnEvent, reader: "lw-run: mark_intake.rs", time: TimeOf::ReadEventIn("event.mark.at"), ..RUN };
/// The run counts failed reads; a change less than 10 minutes after the last event comes later.
const READER: Source = Source {
    scope: Scope::Process,
    period: Period::Rule("at the start of a run and at a change, at most one in 600 s for each reader and path"),
    reader: "lw-run: reader_state.rs",
    time: TimeOf::ReadEventIn("event.reader_state.since"),
    ..RUN
};
/// No code writes this event or the field of `meta.json` today.
const SIGNALS: Source =
    Source { scope: Scope::Host, period: Period::NotKnown, reader: "none: no code writes it today", time: TimeOf::NotKnown, ..RUN };
const KIND: Source = Source { scope: Scope::Line, period: Period::EachLine, reader: "lw-model: model/event_kind.rs", ..RUN };
const UNKNOWN: Source = Source { reader: "lw-model: model/event_kind.rs", period: Period::NotKnown, time: TimeOf::NotKnown, ..KIND };

/// A state that holds until the next event of the kind.
const HOLDS: Kind = K::Level(Hold::NextChange);
/// Each finished start check writes it, also when it is the same.
const EACH_CHECK: Kind = K::Level(Hold::NextRead);
const FOR_RUN: Kind = K::Level(Hold::Run);

const NEVER: &[NotRead] = &[N::Never];
/// A failed read gives 0, or counts as nothing.
const ZERO_WRITTEN: &[NotRead] = &[N::ZeroWritten];
/// It did not happen, or the event was not written (a crash, a full queue: `event.dropped_records`).
const NO_EVENT: &[NotRead] = &[N::NothingThere, N::NoLine];
/// As `NO_EVENT`, and a set can say that the platform does not give it.
const NO_SIGNAL: &[NotRead] = &[N::NothingThere, N::NoLine, N::SignalSet];
const NOT_HERE: &[NotRead] = &[N::NothingThere];
const FALSE: &[NotRead] = &[N::AbsentFalse];

const NONE: FirstReader = F::CollectedOnly;
const CONTEXT: FirstReader = F::Code("lw-core: analyze/stages/context.rs");
const LIMITS: FirstReader = F::Code("lw-core: analyze/limits.rs, named_gap");
const CANDIDATES: FirstReader = F::Code("lw-core: analyze/attribution/candidates.rs, first_for_run");
const KEPT: FirstReader = F::Code("lw-session: kept.rs, take");
const AGE_WAITS: FirstReader = F::Code("lw-session: kept.rs, age_waits");
const MARKS: FirstReader = F::Code("lw-session: evidence/marks.rs");
const CANARY: FirstReader = F::Code("lw-session: daily_canary.rs, push");
const READINESS: FirstReader = F::Code("lw-session: readiness.rs");

pub(super) const RUN_ROWS: &[Row] = &[
    row("event.kind", K::Envelope, U::Word, B::None, NEVER, F::Code("lw-core: analyze/ingest.rs"), &KIND),
    // A kind of a newer version, as this version reads it. This version never writes it.
    row("event.unknown", K::Envelope, U::None, B::None, &[N::NothingThere], NONE, &UNKNOWN),
    row("event.start", K::Event, U::None, B::None, &[N::NoLine], READINESS, &RUN),
    row("event.start.version", K::Event, U::Name, B::None, NEVER, NONE, &RUN),
    // Absent: a new session, or the true time is not known.
    row("event.start.gap_s", K::Event, U::Seconds, B::None, &[N::NothingThere, N::Absent], LIMITS, &GAP),
    row("event.start.boot_id", K::Event, U::Name, B::None, &[N::Placeholder("unknown")], NONE, &RUN),
    // Absent: no heartbeat file of a run before, or it was not readable. The placeholder is the one of that run.
    row("event.start.prev_boot_id", K::Event, U::Name, B::None, &[N::NothingThere, N::Absent, N::Placeholder("unknown")], NONE, &BOOT),
    // Absent: the run goes on, or it crashed.
    row("event.stop", K::Event, U::None, B::None, NO_EVENT, F::Code("lw-session: acc.rs, take"), &STOP),
    row("event.stop.reason", K::Event, U::Word, B::None, NEVER, F::Code("lw-session: acc.rs, take"), &STOP),
    row("event.readiness", K::Event, U::None, B::None, &[N::NoLine], READINESS, &READY),
    row("event.readiness.level", EACH_CHECK, U::Word, B::None, NEVER, READINESS, &READY),
    row("event.state_change", K::Event, U::None, B::None, NO_EVENT, NONE, &STATE),
    row("event.state_change.iface", K::Key, U::Name, B::None, NEVER, NONE, &STATE),
    row("event.state_change.from", K::Event, U::Word, B::None, NEVER, NONE, &STATE),
    row("event.state_change.to", HOLDS, U::Word, B::None, NEVER, NONE, &STATE),
    row("event.state_change.prev_duration_s", K::Event, U::Seconds, B::None, NEVER, NONE, &STATE),
    row("event.verdict_change", K::Event, U::None, B::None, NO_EVENT, CANARY, &VERDICT),
    row("event.verdict_change.from", K::Event, U::Word, B::None, NEVER, NONE, &VERDICT),
    row("event.verdict_change.to", HOLDS, U::Word, B::None, NEVER, NONE, &VERDICT),
    // They say what the word in `from` or `to` hides from an older reader (`model/verdict_stored.rs`).
    row("event.verdict_change.from_router_unproven", K::Event, U::YesNo, B::None, FALSE, NONE, &VERDICT),
    row("event.verdict_change.to_router_unproven", HOLDS, U::YesNo, B::None, FALSE, NONE, &VERDICT),
    row("event.verdict_change.prev_duration_s", K::Event, U::Seconds, B::None, NEVER, NONE, &VERDICT),
    // The writer compares the verdict only (`tick/verdict_track.rs`): a stall that starts or ends alone writes no event.
    row("event.verdict_change.host_stalled", K::Event, U::YesNo, B::None, FALSE, CANARY, &VERDICT),
    row("event.clock_jump", K::Event, U::None, B::None, NO_SIGNAL, CONTEXT, &CLOCK),
    row("event.clock_jump.wall_delta_s", K::Event, U::Seconds, B::None, NEVER, CONTEXT, &CLOCK),
    // `lw-clock` gives 0 for a clock that it could not read, and the difference is never below 0.
    row("event.clock_jump.mono_delta_s", K::Event, U::Seconds, B::None, ZERO_WRITTEN, NONE, &CLOCK),
    row("event.suspend_gap", K::Event, U::None, B::None, NO_SIGNAL, CONTEXT, &CLOCK),
    row("event.suspend_gap.secs", K::Event, U::Seconds, B::None, NEVER, LIMITS, &CLOCK),
    row("event.dropped_records", K::Event, U::None, B::None, NO_EVENT, CONTEXT, &DROPS),
    row(
        "event.dropped_records.count",
        K::Counter(Since::Other("the event dropped_records before, or the start of the run")),
        U::Count,
        B::None,
        NEVER,
        CONTEXT,
        &DROPS,
    ),
    row("event.disk_pressure", K::Event, U::None, B::None, NO_EVENT, NONE, &DISK),
    row("event.disk_pressure.free_bytes", K::Event, U::Bytes, B::None, NEVER, NONE, &DISK),
    // A new run starts at `normal` and writes no event for it: the mode of the run before does not hold.
    row("event.disk_pressure.mode", HOLDS, U::Word, B::None, NEVER, NONE, &DISK),
    row("event.task_restart", K::Event, U::None, B::None, NO_EVENT, CONTEXT, &TASK),
    row("event.task_restart.task", K::Event, U::Name, B::None, NEVER, CONTEXT, &TASK),
    row("event.task_restart.error", K::Event, U::Text, B::None, NEVER, CONTEXT, &TASK),
    row("event.note", K::Event, U::None, B::None, NO_EVENT, F::Code("lw-core: analyze/hop.rs"), &NOTE),
    row("event.note.text", K::Event, U::Text, B::None, NEVER, F::Code("lw-core: analyze/hop.rs"), &NOTE),
    row("event.host_alert", K::Event, U::None, B::None, NO_SIGNAL, CONTEXT, &ALERT),
    row("event.host_alert.alert", K::Event, U::Word, B::None, NEVER, CONTEXT, &ALERT),
    row("event.host_alert.detail", K::Event, U::Text, B::None, NEVER, CONTEXT, &ALERT),
    // Absent: the alert is about the whole host.
    row("event.host_alert.iface", K::Key, U::Name, B::None, NOT_HERE, CANDIDATES, &ALERT),
    // The sensor of the alert has no cause to give.
    row("event.host_alert.cause", K::Event, U::Word, B::None, NOT_HERE, CANDIDATES, &ALERT),
];

pub(super) const STORE_ROWS: &[Row] = &[
    row("event.retention", K::Event, U::None, B::None, NO_EVENT, KEPT, &PASS),
    // The writer compares `clock` and `over_budget_bytes` with a state file, so they hold also over a restart of linkwatch.
    row("event.retention.clock", HOLDS, U::Word, B::None, NEVER, AGE_WAITS, &PASS),
    // The writer always has it (`retention/mod.rs`, `event_of`).
    row("event.retention.since", K::Event, U::Time, B::None, NEVER, AGE_WAITS, &PASS),
    // Absent: the clock state is no `hold`.
    row("event.retention.until", K::Event, U::Time, B::None, NOT_HERE, AGE_WAITS, &PASS),
    // Absent: the clock is not ahead of the data.
    row("event.retention.ahead_days", K::Event, U::Days, B::None, NOT_HERE, AGE_WAITS, &PASS),
    row("event.retention.ahead_at", K::Event, U::Time, B::None, NOT_HERE, AGE_WAITS, &PASS),
    // A change of this number alone writes no event. A folder that could not be read counts as no day.
    row("event.retention.age_backlog_days", K::Event, U::Count, B::None, ZERO_WRITTEN, AGE_WAITS, &PASS),
    // Absent: the data folder is not above its limit, or it could not be read.
    row(
        "event.retention.over_budget_bytes",
        HOLDS,
        U::Bytes,
        B::None,
        &[N::NothingThere, N::Absent],
        F::Code("lw-session: kept.rs, over_budget"),
        &PASS,
    ),
    row("event.retention.deleted", K::List, U::None, B::None, &[N::EmptyList], KEPT, &PASS),
    row("event.retention.deleted[].session", K::Key, U::Name, B::None, NEVER, KEPT, &PASS),
    row("event.retention.deleted[].day", K::Event, U::Time, B::None, NEVER, KEPT, &PASS),
    row("event.retention.deleted[].rule", K::Event, U::Word, B::None, NEVER, KEPT, &PASS),
    // A file that was gone, or that could not be deleted or measured, counts 0.
    row("event.retention.deleted[].bytes", K::Event, U::Bytes, B::None, ZERO_WRITTEN, NONE, &PASS),
    row("event.retention.deleted[].bundle", K::Event, U::YesNo, B::None, FALSE, KEPT, &PASS),
    row("event.evidence_level", K::Event, U::None, B::None, &[N::NoLine], NONE, &EVIDENCE),
    row("event.evidence_level.level", HOLDS, U::Word, B::None, NEVER, NONE, &EVIDENCE),
    row("event.evidence_level.configured", FOR_RUN, U::Word, B::None, NEVER, NONE, &EVIDENCE),
    // Absent: the level is not `deep`.
    row("event.evidence_level.until", HOLDS, U::Time, B::None, NOT_HERE, NONE, &EVIDENCE),
    row("event.evidence_level.why", K::Event, U::Word, B::None, NEVER, NONE, &EVIDENCE),
    // Not written: each source of the level is open. A change of this list alone writes no event.
    row("event.evidence_level.not_met", K::List, U::Word, B::None, NOT_HERE, NONE, &EVIDENCE),
    row("event.mark", K::Event, U::None, B::None, NO_EVENT, MARKS, &MARK),
    row("event.mark.id", K::Key, U::Name, B::None, NEVER, MARKS, &MARK),
    row("event.mark.at", K::Event, U::Time, B::None, NEVER, MARKS, &MARK),
    row("event.mark.source", K::Event, U::Word, B::None, NEVER, MARKS, &MARK),
    row("event.mark.note", K::Event, U::Text, B::None, NOT_HERE, MARKS, &MARK),
    row("event.mark.late", K::Event, U::YesNo, B::None, FALSE, MARKS, &MARK),
    row("event.reader_state", K::Event, U::None, B::None, &[N::NoLine], NONE, &READER),
    row("event.reader_state.reader", K::Key, U::Word, B::None, NEVER, NONE, &READER),
    // Absent: the reader is one for the whole host.
    row("event.reader_state.iface", K::Key, U::Name, B::None, NOT_HERE, NONE, &READER),
    row("event.reader_state.state", HOLDS, U::Word, B::None, NEVER, NONE, &READER),
    // Absent: `on` or `off`, which need no cause.
    row("event.reader_state.why", HOLDS, U::Word, B::None, NOT_HERE, NONE, &READER),
    row(
        "event.reader_state.changes",
        K::Counter(Since::Other("the event reader_state before, of the same reader and path")),
        U::Count,
        B::None,
        &[N::AbsentZero],
        NONE,
        &READER,
    ),
    // Absent: the time of the event.
    row("event.reader_state.since", K::Event, U::Time, B::None, NOT_HERE, NONE, &READER),
    // Absent: another reader than `dns_servers`, or not read.
    row("event.reader_state.left_out_ipv6", HOLDS, U::Count, B::None, &[N::NothingThere, N::Absent], NONE, &READER),
    row("event.reader_state.left_out_port", HOLDS, U::Count, B::None, &[N::NothingThere, N::Absent], NONE, &READER),
    // Absent: `meta.signals` holds.
    row("event.signals", K::Event, U::None, B::None, &[N::NoLine], NONE, &SIGNALS),
    row("event.signals.platform", FOR_RUN, U::Word, B::None, NEVER, NONE, &SIGNALS),
    row("event.signals.given", K::List, U::Word, B::None, NEVER, NONE, &SIGNALS),
    row("event.signals.missing{}", K::Map, U::Word, B::None, NEVER, NONE, &SIGNALS),
];
