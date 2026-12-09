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
            2 => Ok(Script(vec![Ok(Polled { events: vec![oom()], full: true, ..Polled::default() })])),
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

/// The CPU time of the reader on the journal of this host, per hour, and the bytes of its facts.
/// A poll that reads nothing takes 1 s (lw-sense test `an_idle_poll_waits...`): 3600 polls an hour.
/// Needs read access to the journal. `cargo test --release -p lw-run journal_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement on a Linux host, not a check"]
fn journal_cost() {
    const POLLS: u32 = 60;
    let cpu_ns = || -> u64 {
        let text = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
        text.split_whitespace().next().unwrap().parse().unwrap()
    };
    let ifaces = [("eth0".to_string(), IfaceRole::Ethernet)];
    let mut reader = match Reader::open(&journal::default_dirs(), std::path::Path::new("/"), &ifaces) {
        Ok(r) => r,
        Err(e) => panic!("journal not read ({:?}): {:#}", e.why, e.error),
    };
    let (before, mut full, mut facts, mut bytes) = (cpu_ns(), 0, 0, 0);
    for _ in 0..POLLS {
        let polled = reader.poll().unwrap();
        full += usize::from(polled.full);
        let events = polled.events;
        facts += events.len();
        bytes += events.iter().map(|e| serde_json::to_string(e).unwrap().len() + 1).sum::<usize>();
    }
    let per_poll = |v: f64| v / f64::from(POLLS);
    println!(
        "cost: journal reader {:.1} ms CPU per hour; {facts} facts, {bytes} bytes in {POLLS} polls ({full} full); {:.0} bytes per day",
        per_poll((cpu_ns() - before) as f64) * 3600.0 / 1e6,
        per_poll(bytes as f64) * 86400.0
    );
}
