//! How long the monitor was stopped before this start (task 0827). The wall clock can step while
//! nothing runs, so the gap is checked against the clocks that nobody moves.
//!
//! The gap starts at the *last sign*: the last line, or the heartbeat when it is newer. A line has
//! the monotonic clock only, which stops in a sleep; the heartbeat has the boot clock too.
//!
//! | The run before | `gap_s` |
//! |---|---|
//! | no heartbeat, or a boot id that is not known | by the wall clock; `prev_boot_id` is absent or "unknown": not checked |
//! | another boot (both clocks started at 0 again) | by the wall clock; the two boot ids of `start` differ: not checked |
//! | the boot clock proves that there was no step since the heartbeat | by the wall clock, as before task 0827 |
//! | a step, the last sign is the heartbeat | by the boot clock: the true time, sleep included |
//! | a step or not known, but the wall clock agrees since the last sign with the monotonic clock, with none or with all of the sleep | by the wall clock: a step came before the last sign |
//! | they do not agree, and the host did not sleep | by the monotonic clock: the true time |
//! | they do not agree, and the host slept | absent: nobody can tell the sleep from the step |
//!
//! Not known: the heartbeat has no `boot_ns` (a version before 0827), or a clock is not readable.
//! The sleep is then the sleep since the boot. A value is never negative. Three cases stay open:
//! - A step after the last line that is as long as the sleep looks like that sleep, or hides it.
//! - A step back before the last line and the same step forward after it: the two clocks agree
//!   again, and the line looks like a line of another boot. The gap then counts from the heartbeat
//!   and is too long by the time between the two (12 s for 3 s), as before task 0827.
//! - The last line is of an event that waited ([`crate::StoreHandle::send_at`]): it has the time of its signal, so
//!   the gap is too long by the wait.

use crate::limits::GAP_STEP_MIN;
use crate::recover::{Heartbeat, LineTime};
use chrono::{DateTime, Utc};

/// The clocks of this host at the open.
pub(crate) struct Now {
    pub at: DateTime<Utc>,
    pub boot_id: String,
    pub mono_ns: u64,
    /// CLOCK_BOOTTIME in ns; 0: not read.
    pub boot_ns: u64,
}

impl Now {
    /// Reads all clocks at once, before the recovery of the files, which can take seconds.
    pub(crate) fn read(clock: &dyn crate::Clock) -> Self {
        let (at, (mono_ns, boot_ns)) = (clock.now(), clock.host_ns());
        Self { at, boot_id: clock.boot_id(), mono_ns, boot_ns }
    }
}

/// Less than this is no step and no sleep, in ms.
const LIMIT_MS: i64 = GAP_STEP_MIN.as_millis() as i64;

/// Seconds since the last sign of the run before (`last`: its last line), or `None` for a new
/// session and for a value that a clock step can have made false.
pub(crate) fn gap_s(hb: Option<&Heartbeat>, last: Option<LineTime>, now: &Now) -> Option<f64> {
    gap_ms(hb, last, now).filter(|ms| *ms >= 0).map(|ms| ms as f64 / 1000.0)
}

fn gap_ms(hb: Option<&Heartbeat>, last: Option<LineTime>, now: &Now) -> Option<i64> {
    let by_wall = (now.at - hb.map(|h| h.ts).max(last.map(|l| l.ts))?).num_milliseconds();
    let Some(hb) = hb.filter(|h| same_boot(&h.boot_id, &now.boot_id)) else {
        return Some(by_wall);
    };
    let (wall, awake) = ((now.at - hb.ts).num_milliseconds(), ms_between(hb.mono_ns, now.mono_ns));
    // With the sleep. `None`: not known.
    let passed = hb.boot_ns.and_then(|then| ms_between(then, now.boot_ns));
    let no_step = passed.is_some_and(|p| (wall - p).abs() < LIMIT_MS);
    let slept = match (passed, awake) {
        (Some(p), Some(a)) => Some(p - a),
        _ => ms_between(now.mono_ns, now.boot_ns),
    };
    // Without a step, a line with an older wall time is no newer line: it is of another boot.
    let newer = |l: &LineTime| l.mono_ns > hb.mono_ns && l.mono_ns <= now.mono_ns && !(no_step && l.ts <= hb.ts);
    let Some(line) = last.filter(newer) else {
        return if no_step && by_wall >= 0 { Some(by_wall) } else { passed.or_else(|| settle(wall, awake?, slept)) };
    };
    let (wall, awake) = ((now.at - line.ts).num_milliseconds(), ms_between(line.mono_ns, now.mono_ns)?);
    let possible = awake - LIMIT_MS + 1..awake + slept.unwrap_or(0) + LIMIT_MS;
    if no_step && wall >= 0 && possible.contains(&wall) { Some(wall) } else { settle(wall, awake, slept) }
}

/// Both ids name one known boot, so its clocks can check a gap between them.
pub(crate) fn same_boot(a: &str, b: &str) -> bool {
    a == b && !matches!(a, "" | "unknown")
}

/// The gap from the wall time and the monotonic time since the last sign, when a step is possible.
fn settle(wall: i64, awake: i64, slept: Option<i64>) -> Option<i64> {
    let near = |gap: i64| (wall - gap).abs() < LIMIT_MS;
    if wall >= 0 && (near(awake) || slept.is_some_and(|s| near(awake + s))) {
        Some(wall)
    } else {
        slept.filter(|s| *s < LIMIT_MS).map(|_| awake)
    }
}

/// The time between two readings of one clock in ns; `None` when it went back, or `now` was not read (0).
fn ms_between(then: u64, now: u64) -> Option<i64> {
    i64::try_from(now.checked_sub(then)? / 1_000_000).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Clock, synth};

    const S: u64 = 1_000_000_000;
    const HOUR: i64 = 3600;

    /// What happens between the heartbeat and the start, in this order.
    #[derive(Clone, Copy, Debug)]
    enum Do {
        /// The host is awake for some seconds.
        Wait(i64),
        Sleep(i64),
        /// The wall clock moves.
        Step(i64),
        /// A line is written.
        Line,
    }
    use Do::*;

    /// How the heartbeat file and the clocks of the open are.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Kind {
        /// Of this version and of this boot.
        New,
        /// Without `boot_ns`; the host slept 1000 s before it.
        Old,
        /// Without `boot_ns`; the host never slept before it.
        OldAwake,
        /// Of the boot before (H2).
        OtherBoot,
        /// Nobody can name the boot.
        UnknownBoot,
        /// The boot clock is not readable at the open.
        NoBootClock,
        /// There is no file.
        Missing,
    }
    use Kind::*;

    fn at(s: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
    }

    struct Host(Now);

    impl Clock for Host {
        fn now(&self) -> DateTime<Utc> {
            self.0.at
        }
        fn host_ns(&self) -> (u64, u64) {
            (self.0.mono_ns, self.0.boot_ns)
        }
        fn boot_id(&self) -> String {
            self.0.boot_id.clone()
        }
    }

    /// The `gap_s` of a real open: a line before the heartbeat, the heartbeat at second 0, then `steps`.
    fn open(kind: Kind, steps: &[Do]) -> Option<f64> {
        let ns = |s: i64| u64::try_from(s).unwrap() * S;
        let slept_before = if kind == OldAwake { 0 } else { 1000 };
        let (mut wall, mut mono, mut boot) = (0, 4000, 4000 + slept_before);
        let line = |seq: u64, wall: i64, mono: i64| {
            let ts = serde_json::to_string(&at(wall)).unwrap();
            format!(
                "{{\"v\":1,\"run\":\"r1\",\"seq\":{seq},\"ts\":{ts},\"mono_ns\":{},\"type\":\"event\",\"kind\":\"note\",\"text\":\"n\"}}\n",
                ns(mono)
            )
        };
        let id = |k| if k == UnknownBoot { "unknown" } else { "b1" };
        let prev = if kind == OtherBoot { "b0" } else { id(kind) };
        let boot_ns = (!matches!(kind, Old | OldAwake)).then(|| ns(boot));
        let hb = Heartbeat { ts: at(0), boot_id: prev.into(), mono_ns: ns(mono), boot_ns };
        let mut lines = line(1, -4, mono - 4);
        for step in steps {
            match *step {
                Wait(s) => (wall, mono, boot) = (wall + s, mono + s, boot + s),
                Sleep(s) => (wall, boot) = (wall + s, boot + s),
                Step(s) => wall += s,
                Line => lines += &line(2, wall, mono),
            }
        }
        if kind == OtherBoot {
            (mono, boot) = (9, 9);
        }
        let now =
            Now { at: at(wall), boot_id: id(kind).into(), mono_ns: ns(mono), boot_ns: if kind == NoBootClock { 0 } else { ns(boot) } };

        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("s1");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::stream_file_name(crate::model::Stream::Events, at(0).date_naive())), lines).unwrap();
        if kind != Missing {
            std::fs::write(dir.join(crate::HEARTBEAT_FILE), serde_json::to_vec(&hb).unwrap()).unwrap();
        }
        crate::prepare(d.path(), &synth::meta("s1", at(0)), &Host(now)).unwrap().info.gap_s
    }

    /// The last sign is the heartbeat, or a line 9 s after it; the start is 3 s after the last sign (30 s in
    /// one row).
    /// Steps and sleeps of all orders. Columns: the gap with a heartbeat of this version, with an old
    /// one, and with an old one when the host never slept before it.
    #[test]
    fn the_gap_of_a_restart_is_true_or_absent() {
        const H8: i64 = 8 * HOUR;
        type Row<'a> = (&'a str, &'a [Do], [Option<f64>; 3]);
        let (t, none, slept, awake) = (Some(3.0), None, Some(3.0 + H8 as f64), Some(30.0));
        let rows: &[Row] = &[
            ("heartbeat last, no step", &[Wait(3)], [t, t, t]),
            ("heartbeat last, step back", &[Step(-HOUR), Wait(3)], [t, none, t]),
            ("heartbeat last, step forward", &[Step(HOUR), Wait(3)], [t, none, t]),
            ("heartbeat last, sleep", &[Sleep(H8), Wait(3)], [slept, none, slept]),
            ("heartbeat last, sleep and step back", &[Sleep(H8), Step(-HOUR), Wait(3)], [slept, none, none]),
            ("heartbeat last, sleep and step forward", &[Step(HOUR), Sleep(H8), Wait(3)], [slept, none, none]),
            // The line that the heartbeat is written with has its clocks: the heartbeat is the last sign, with its boot clock.
            ("line of the heartbeat, sleep and step back", &[Line, Sleep(H8), Step(-HOUR), Wait(3)], [slept, none, none]),
            ("line, no step", &[Wait(9), Line, Wait(3)], [t, t, t]),
            ("step +3 s, line", &[Step(3), Wait(9), Line, Wait(3)], [t, t, t]),
            ("step -3 s, line", &[Step(-3), Wait(9), Line, Wait(3)], [t, t, t]),
            ("step back 1 h, line", &[Step(-HOUR), Wait(9), Line, Wait(3)], [t, t, t]),
            ("step forward 1 h, line", &[Step(HOUR), Wait(9), Line, Wait(3)], [t, t, t]),
            ("line, step back 1 h", &[Wait(9), Line, Step(-HOUR), Wait(3)], [t, none, t]),
            ("line, step forward 1 h", &[Wait(9), Line, Step(HOUR), Wait(3)], [t, none, t]),
            ("sleep, line", &[Sleep(H8), Wait(9), Line, Wait(3)], [t, t, t]),
            ("line, sleep", &[Wait(9), Line, Sleep(H8), Wait(3)], [slept, none, slept]),
            ("sleep, step +3 s, line", &[Sleep(H8), Step(3), Wait(9), Line, Wait(3)], [t, t, t]),
            ("sleep, step -3 s, line", &[Sleep(H8), Step(-3), Wait(9), Line, Wait(3)], [t, t, t]),
            ("sleep, step back of the sleep, line", &[Sleep(H8), Step(-H8), Wait(9), Line, Wait(3)], [t, t, t]),
            ("sleep, line, step -5 s", &[Sleep(H8), Wait(9), Line, Step(-5), Wait(3)], [none, none, none]),
            ("sleep, line, step forward 1 h", &[Sleep(H8), Wait(9), Line, Step(HOUR), Wait(3)], [none, none, none]),
            ("line, sleep, step back", &[Wait(9), Line, Sleep(H8), Step(-HOUR), Wait(3)], [none, none, none]),
            ("step back, line, sleep", &[Step(-HOUR), Wait(9), Line, Sleep(H8), Wait(3)], [slept, none, slept]),
            ("step forward, line, sleep", &[Step(HOUR), Wait(9), Line, Sleep(H8), Wait(3)], [slept, none, slept]),
            ("sleep, line, sleep", &[Sleep(H8), Wait(9), Line, Sleep(HOUR), Wait(3)], [Some(3.0 + HOUR as f64), none, none]),
            ("sleep, step, line, sleep", &[Sleep(H8), Step(5), Wait(9), Line, Sleep(HOUR), Wait(3)], [none, none, none]),
            ("steps back and forward around the line", &[Step(-5), Wait(9), Line, Step(5), Wait(3)], [t, none, t]),
            // The wall time since the line is 25 s, less than the host was awake.
            ("small steps that undo each other around the line", &[Step(5), Wait(9), Line, Step(-5), Wait(30)], [awake, none, awake]),
            ("steps that undo each other around the line", &[Step(HOUR), Wait(9), Line, Step(-HOUR), Wait(3)], [t, none, t]),
        ];
        let mut wrong = Vec::new();
        for (row, steps, want) in rows {
            for (kind, want) in [New, Old, OldAwake].into_iter().zip(want) {
                let got = open(kind, steps);
                if got != *want {
                    wrong.push(format!("{row}, {kind:?}: {got:?}, not {want:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Where no clock can prove the gap, it stays the wall time and the boot ids say so; a time
    /// before the stop is absent.
    #[test]
    fn a_gap_that_nobody_can_check_is_the_wall_time_or_absent() {
        for kind in [OtherBoot, UnknownBoot, Missing] {
            assert_eq!(open(kind, &[Wait(9), Line, Wait(3)]), Some(3.0), "{kind:?}");
            assert_eq!(open(kind, &[Wait(9), Line, Step(HOUR), Wait(3)]), Some(3603.0), "{kind:?}: a step forward");
            assert_eq!(open(kind, &[Wait(9), Line, Step(-HOUR), Wait(3)]), None, "{kind:?}: a step back");
        }
        let day = tempfile::tempdir().unwrap();
        let now = Host(Now { at: at(0), boot_id: "b1".into(), mono_ns: S, boot_ns: S });
        assert_eq!(crate::prepare(day.path(), &synth::meta("s1", at(0)), &now).unwrap().info.gap_s, None, "a new session");
    }

    /// Without a boot clock the monotonic clock still proves a gap without a sleep; nothing else is known.
    #[test]
    fn a_boot_clock_that_is_not_readable_proves_no_step() {
        assert_eq!(open(NoBootClock, &[Wait(9), Line, Wait(3)]), Some(3.0));
        assert_eq!(open(NoBootClock, &[Wait(9), Line, Step(HOUR), Wait(3)]), None);
        assert_eq!(open(NoBootClock, &[Step(HOUR), Wait(3)]), None);
    }

    /// The lines after the heartbeat are lost in a crash, so the last line is of the boot before: its
    /// monotonic time says nothing. The gap counts from the heartbeat.
    #[test]
    fn a_last_line_of_another_boot_does_not_count() {
        let hb = Heartbeat { ts: at(0), boot_id: "b1".into(), mono_ns: 4000 * S, boot_ns: Some(4000 * S) };
        for (step, line_mono) in [(0, 4001), (0, 90_000), (HOUR, 90_000)] {
            let now = Now { at: at(3 + step), boot_id: "b1".into(), mono_ns: 4003 * S, boot_ns: 4003 * S };
            let last = LineTime { ts: at(-100), mono_ns: line_mono * S };
            assert_eq!(gap_s(Some(&hb), Some(last), &now), Some(3.0), "step {step}, line at {line_mono} s");
        }
    }

    /// The limit of a step is 2 s.
    #[test]
    fn a_step_below_the_limit_keeps_the_wall_time() {
        assert_eq!(open(New, &[Wait(9), Line, Step(1), Wait(3)]), Some(4.0));
        assert_eq!(open(New, &[Wait(9), Line, Step(2), Wait(3)]), Some(3.0));
        assert_eq!(open(New, &[Step(1), Wait(3)]), Some(4.0));
        assert_eq!(open(New, &[Step(2), Wait(3)]), Some(3.0));
    }
}
