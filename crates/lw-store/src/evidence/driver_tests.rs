//! The bundle work of the open session while a builder waits for its turn, or after an index write
//! that failed (review 0610 r1).

use super::jobs::{finish_bundles, turn};
use super::redact_tests::{outage, planted_session, t0};
use super::*;
use crate::model::EvidenceStatus;
use std::time::Duration;

/// A bundle takes some milliseconds; a slow host gets more.
const PATIENCE: Duration = Duration::from_secs(30);

struct At(DateTime<Utc>);

impl crate::Clock for At {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

/// An open session whose recovery at open is done. It is one day after `t0`, so an incident at `t0`
/// that the daily report names is old from its first moment.
struct Open {
    d: tempfile::TempDir,
    dir: PathBuf,
    driver: Driver,
    _rt: tokio::runtime::Runtime,
}

const DAY: TimeDelta = TimeDelta::days(1);

impl Open {
    fn new() -> Self {
        let d = tempfile::tempdir().unwrap();
        let dir = planted_session(d.path(), "live");
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let driver = Driver::new(dir.clone(), Arc::new(At(t0() + DAY)), rt.handle().clone(), &crate::retention::Incident::default());
        let mut open = Self { d, dir, driver, _rt: rt };
        open.driver.tick(false);
        open.end_of_job();
        open
    }

    fn end_of_job(&mut self) {
        self.driver.running.take().unwrap().recv().unwrap();
    }

    fn send(&self, kind: EvidenceKind, onset: DateTime<Utc>) {
        self.driver.queue.lock().unwrap().push(Trigger { kind, ..outage(onset, 10) });
    }

    fn status(&self) -> Vec<EvidenceStatus> {
        index::read(&self.dir).unwrap().entries.iter().map(|e| e.status).collect()
    }

    /// The driver takes an old `report` trigger, and its build waits for the turn.
    fn report_waits(&mut self) {
        self.send(EvidenceKind::Report, t0());
        self.driver.tick(false);
        while self.status().is_empty() {
            assert!(!matches!(self.driver.running.as_ref().unwrap().try_recv(), Ok(())), "the job ended with no entry");
            std::thread::yield_now();
        }
    }
}

/// S1 A: a split comes with a mark waiting, while the bundle of a `report` trigger waits for its turn.
#[test]
fn a_close_does_not_end_the_entry_of_a_build_that_waits() {
    let mut open = Open::new();
    let other_build = turn(Order::First);
    open.report_waits();
    open.send(EvidenceKind::Mark, t0() + DAY);
    open.driver.close(false);
    assert_eq!(open.status(), [EvidenceStatus::Pending; 2]);
    drop(other_build);
    assert_eq!(finish_bundles(open.d.path(), PATIENCE), 0);
    assert_eq!(open.status(), [EvidenceStatus::Written; 2]);
}

/// The step that ends old entries waits for the turn; then the session closes with a `report` trigger
/// in the queue. The entry has a builder, so the step leaves it alone.
#[test]
fn an_entry_of_the_close_does_not_end_in_a_step_that_waits() {
    let mut open = Open::new();
    let other_build = turn(Order::First);
    open.driver.tick(false);
    open.send(EvidenceKind::Report, t0());
    open.driver.close(false);
    drop(other_build);
    assert_eq!(finish_bundles(open.d.path(), PATIENCE), 0);
    assert_eq!(open.status(), [EvidenceStatus::Written]);
}

/// S1 B: a retention pass while the build waits. After the build nothing holds the days.
#[test]
fn an_old_entry_keeps_its_days_while_its_build_waits() {
    let mut open = Open::new();
    let days = |o: &Open| protected_days(&o.dir, Some(&o.driver.queue), t0() + DAY, 3);
    let other_build = turn(Order::First);
    open.report_waits();
    while !open.driver.queue.lock().unwrap().is_empty() {
        std::thread::yield_now(); // the trigger leaves the queue after its entry is there
    }
    assert_eq!(days(&open), [(t0().date_naive(), t0().date_naive())]);
    drop(other_build);
    open.end_of_job();
    assert_eq!((open.status(), days(&open)), (vec![EvidenceStatus::Written], vec![]));
}

/// N1: the bundle file was written, the index was not. The step that ends old entries finds the file.
#[test]
fn an_old_entry_with_a_complete_bundle_becomes_written_in_the_open_session() {
    let mut open = Open::new();
    process(&open.dir, &outage(t0(), 10), t0() + DAY, false).unwrap();
    index::update(&open.dir, |i| i.entries[0].status = EvidenceStatus::Pending).unwrap();
    open.driver.tick(false);
    open.end_of_job();
    assert_eq!(open.status(), [EvidenceStatus::Written]);
}
