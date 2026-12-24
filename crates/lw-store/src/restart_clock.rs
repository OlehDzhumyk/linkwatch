//! How long the monitor was stopped before this start (task 0827). The wall clock can step while
//! nothing runs, so the gap is checked against the boot clock of the last heartbeat.
//!
//! | The heartbeat of the run before | `gap_s` |
//! |---|---|
//! | none, or a boot id that is not known | by the wall clock; `prev_boot_id` is absent or "unknown": not checked |
//! | of another boot (the boot clock started at 0 again) | by the wall clock; the two boot ids of `start` differ: not checked |
//! | of this boot, both clocks agree | by the wall clock, as before task 0827 |
//! | of this boot, the clocks differ | the boot clock since that heartbeat: the true time, sleep included |
//! | of this boot, without `boot_ns` (a version before 0827), CLOCK_MONOTONIC differs | absent: a sleep or a step, nobody can tell |
//! | of this boot, a clock is not readable | absent |
//!
//! A wall time before the stop is a proved step: the value is absent, never negative and never 0.

use crate::limits::GAP_STEP_MIN;
use crate::recover::Heartbeat;
use chrono::{DateTime, Utc};
use std::time::Duration;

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
        Self { at: clock.now(), boot_id: clock.boot_id(), mono_ns: lw_clock::mono_ns(), boot_ns: clock.boot_ns() }
    }
}

/// Seconds since `stopped` (the last sign of the run before), or `None` for a new session and for
/// a value that a clock step can have made false.
pub(crate) fn gap_s(hb: Option<&Heartbeat>, stopped: Option<DateTime<Utc>>, now: &Now) -> Option<f64> {
    let wall_ms = (now.at - stopped?).num_milliseconds();
    let by_wall = (wall_ms >= 0).then_some(wall_ms as f64 / 1000.0);
    let Some(hb) = hb.filter(|h| h.boot_id == now.boot_id && !matches!(h.boot_id.as_str(), "" | "unknown")) else {
        return by_wall;
    };
    let boot = hb.boot_ns.and_then(|then| between(then, now.boot_ns));
    let passed = if hb.boot_ns.is_some() { boot } else { between(hb.mono_ns, now.mono_ns) }?;
    let step_ms = (now.at - hb.ts).num_milliseconds() - i64::try_from(passed.as_millis()).unwrap_or(i64::MAX);
    if step_ms.unsigned_abs() < GAP_STEP_MIN.as_millis() as u64 {
        return by_wall;
    }
    boot.map(|b| b.as_millis() as f64 / 1000.0)
}

/// The time between two readings of one clock in ns; `None` when one was not read (0) or it went back.
fn between(then: u64, now: u64) -> Option<Duration> {
    if then == 0 || now == 0 { None } else { now.checked_sub(then).map(Duration::from_nanos) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Clock, META_FILE, synth};

    const S: u64 = 1_000_000_000;
    const HOUR: i64 = 3600;
    /// The host slept 1000 s of the time before the heartbeat.
    const SLEPT: u64 = 1000;

    fn at(s: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
    }

    /// The heartbeat at wall second 0: 5000 s after the boot.
    fn beat(boot_id: &str) -> Heartbeat {
        Heartbeat { ts: at(0), boot_id: boot_id.into(), mono_ns: (5000 - SLEPT) * S, boot_ns: Some(5000 * S) }
    }

    /// `true_s` after the heartbeat; the wall clock moved by `step`; the host slept `slept` of it.
    fn now(true_s: i64, step: i64, slept: i64) -> Now {
        let ns = |s: i64| u64::try_from(s).unwrap() * S;
        Now { at: at(true_s + step), boot_id: "b1".into(), mono_ns: ns(4000 + true_s - slept), boot_ns: ns(5000 + true_s) }
    }

    /// The last line is 7 s after the heartbeat; the start is 60 s after it.
    #[test]
    fn the_gap_of_a_restart_is_true_or_absent() {
        let old = |b: &str| Heartbeat { boot_ns: None, ..beat(b) };
        let rows = [
            ("no step", Some(beat("b1")), now(60, 0, 0), Some(53.0)),
            ("a sleep of 1 h stays", Some(beat("b1")), now(HOUR + 60, 0, HOUR), Some(3653.0)),
            ("I1: step back 1 h", Some(beat("b1")), now(60, -HOUR, 0), Some(60.0)),
            ("I1: step forward 1 h", Some(beat("b1")), now(60, HOUR, 0), Some(60.0)),
            ("a sleep of 2 h and a step back of 1 h", Some(beat("b1")), now(2 * HOUR, -HOUR, 2 * HOUR), Some(7200.0)),
            ("under the limit: not a step", Some(beat("b1")), now(60, 1, 0), Some(54.0)),
            ("at the limit: a step", Some(beat("b1")), now(60, 2, 0), Some(60.0)),
            ("H2: the host started again", Some(beat("b0")), Now { mono_ns: 9 * S, boot_ns: 9 * S, ..now(60, 0, 0) }, Some(53.0)),
            ("H2: and the clock is behind", Some(beat("b0")), now(60, -HOUR, 0), None),
            ("old heartbeat, no step", Some(old("b1")), now(60, 0, 0), Some(53.0)),
            ("old heartbeat, step forward", Some(old("b1")), now(60, HOUR, 0), None),
            ("old heartbeat, a sleep looks as a step", Some(old("b1")), now(HOUR + 60, 0, HOUR), None),
            ("no heartbeat", None, now(60, 0, 0), Some(53.0)),
            ("no heartbeat, the clock is behind", None, now(60, -HOUR, 0), None),
            ("the boot clock is not readable", Some(beat("b1")), Now { boot_ns: 0, ..now(60, 0, 0) }, None),
            ("the boot clock went back", Some(beat("b1")), Now { boot_ns: S, ..now(60, 0, 0) }, None),
        ];
        for (row, hb, now, want) in rows {
            assert_eq!(gap_s(hb.as_ref(), Some(at(7)), &now), want, "{row}");
        }
        assert_eq!(gap_s(None, None, &now(60, 0, 0)), None, "a new session");
        for id in ["unknown", ""] {
            let far = Now { boot_id: id.into(), ..now(60, HOUR, 0) };
            assert_eq!(gap_s(Some(&beat(id)), Some(at(7)), &far), Some(3653.0), "boot id {id:?} proves nothing");
        }
    }

    /// The clocks of an open that the test sets.
    struct Host(Now);

    impl Clock for Host {
        fn now(&self) -> DateTime<Utc> {
            self.0.at
        }
        fn boot_ns(&self) -> u64 {
            self.0.boot_ns
        }
        fn boot_id(&self) -> String {
            self.0.boot_id.clone()
        }
    }

    /// The open of a session uses the rule, with the heartbeat file on the disk.
    #[test]
    fn an_open_checks_the_gap_against_the_boot_clock() {
        for (step, want) in [(0, Some(60.0)), (HOUR, Some(60.0)), (-HOUR, Some(60.0))] {
            let d = tempfile::tempdir().unwrap();
            let dir = d.path().join("s1");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(crate::HEARTBEAT_FILE), serde_json::to_vec(&beat("b1")).unwrap()).unwrap();
            let prep = crate::prepare(d.path(), &synth::meta("s1", at(0)), &Host(now(60, step, 0))).unwrap();
            assert_eq!((prep.info.gap_s, prep.info.prev_boot_id.as_deref()), (want, Some("b1")), "step {step}");
            assert!(dir.join(META_FILE).exists());
        }
    }
}
