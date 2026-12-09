use super::*;
use std::cell::Cell;

#[test]
fn a_run_that_is_dropped_without_a_stop_request_ends_the_thread() {
    let (tx, rx) = watch::channel(false);
    assert!(!stop_wanted(&rx));
    drop(tx);
    assert!(stop_wanted(&rx));
}

/// Polls that give `script` in turn, then fail.
struct Script(Vec<anyhow::Result<Polled>>);

impl Source for Script {
    fn poll(&mut self) -> anyhow::Result<Polled> {
        if self.0.is_empty() { anyhow::bail!("corrupt file") } else { self.0.remove(0) }
    }
}

fn denied() -> OpenError {
    OpenError { why: LogNotSeen::Permission, error: anyhow::anyhow!("permission denied") }
}

fn oom() -> EventKind {
    EventKind::LogFact(LogFact::new(LogTemplate::OomKill))
}

#[test]
fn no_read_permission_is_one_not_seen_and_a_new_try_each_pause() {
    let (mut stored, tries, pauses) = (Vec::new(), Cell::new(0), Cell::new(0));
    let open = || {
        tries.set(tries.get() + 1);
        Err::<Script, _>(denied())
    };
    follow(open, |e| stored.push(e), |_| pauses.set(pauses.get() + 1), || pauses.get() == 5);
    assert_eq!(tries.get(), 5, "one try each pause");
    assert_eq!(stored, [EventKind::LogFact(LogFact::not_seen(LogNotSeen::Permission))], "one entry, not one each try");
}

#[test]
fn a_failed_poll_is_a_gap_and_the_reader_opens_again() {
    let (mut stored, tries, pauses) = (Vec::new(), Cell::new(0), Cell::new(Vec::new()));
    let open = || {
        tries.set(tries.get() + 1);
        match tries.get() {
            1 => Err(denied()),
            2 => Ok(Script(vec![Ok(Polled { events: vec![oom()], full: true })])),
            _ => Ok(Script(Vec::new())),
        }
    };
    let pause = |d| {
        let mut p = pauses.take();
        p.push(d);
        pauses.set(p);
    };
    let stop = || {
        let p = pauses.take();
        let n = p.len();
        pauses.set(p);
        n == 4
    };
    follow(open, |e| stored.push(e), pause, stop);
    let gap = EventKind::LogFact(LogFact::new(LogTemplate::Gap));
    assert_eq!(stored, [EventKind::LogFact(LogFact::not_seen(LogNotSeen::Permission)), oom(), gap.clone(), gap]);
    assert_eq!(pauses.take(), [limits::RETRY, limits::BUSY, limits::RETRY, limits::RETRY], "a full poll pauses before the next");
}
