use super::*;
use std::cell::{Cell, RefCell};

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
    let open = |_: &[(String, IfaceRole)]| {
        tries.set(tries.get() + 1);
        Err::<Script, _>(denied())
    };
    let list = hot_add::IfaceList::default();
    follow(|| list.get(), open, |e| stored.push(e), |_| pauses.set(pauses.get() + 1), || pauses.get() == 5);
    assert_eq!(tries.get(), 5, "one try each pause");
    assert_eq!(stored, [EventKind::LogFact(LogFact::not_seen(LogNotSeen::Permission))], "one entry, not one each try");
}

#[test]
fn a_failed_poll_is_a_gap_and_the_reader_opens_again() {
    let (mut stored, tries, pauses) = (Vec::new(), Cell::new(0), Cell::new(Vec::new()));
    let open = |_: &[(String, IfaceRole)]| {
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
    let list = hot_add::IfaceList::default();
    follow(|| list.get(), open, |e| stored.push(e), pause, stop);
    let gap = EventKind::LogFact(LogFact::new(LogTemplate::Gap));
    assert_eq!(stored, [EventKind::LogFact(LogFact::not_seen(LogNotSeen::Permission)), oom(), gap.clone(), gap]);
    assert_eq!(pauses.take(), [limits::RETRY, limits::BUSY, limits::RETRY, limits::RETRY], "a full poll pauses before the next");
}

/// The journal entries of one library step (`BATCH` of lw-sense).
const STEP: usize = 512;

/// A reader `backlog` entries behind the tail at its open. Its first poll adds each list of `adds`
/// to the run list (a hot add while it polls) and gives `full`. Each poll reads one step of at
/// most `STEP` entries and is `behind` when the step was full; entry `hit` is a firmware restart
/// of `wlo1`. At the tail a poll reads nothing.
struct HotAdd<'a> {
    list: &'a hot_add::IfaceList,
    adds: Vec<hot_add::IfaceRoles>,
    full: bool,
    backlog: usize,
    hit: Option<usize>,
    read: usize,
}

impl Source for HotAdd<'_> {
    fn poll(&mut self) -> anyhow::Result<Polled> {
        let first = !self.adds.is_empty();
        for add in self.adds.drain(..) {
            self.list.add_new(add);
        }
        let raw = STEP.min(self.backlog - self.read);
        let step = self.read..self.read + raw;
        self.read += raw;
        let events = if self.hit.is_some_and(|h| step.contains(&h)) { restart() } else { Vec::new() };
        Ok(Polled { events, full: self.full && first, behind: raw == STEP, ..Polled::default() })
    }
}

/// A reader at the tail whose first poll adds `adds`.
fn at_tail(list: &hot_add::IfaceList, adds: Vec<hot_add::IfaceRoles>) -> HotAdd<'_> {
    HotAdd { list, adds, full: false, backlog: 0, hit: None, read: 0 }
}

/// The events of a firmware restart of `wlo1`: the fact and its `driver_reset`.
fn restart() -> Vec<EventKind> {
    let fact = LogFact { iface: Some("wlo1".into()), ..LogFact::new(LogTemplate::FirmwareRestart) };
    vec![EventKind::LogFact(fact), EventKind::host_alert(HostAlertKind::DriverReset, "wlo1: firmware restart", Some("wlo1"))]
}

fn wifi(name: &str) -> hot_add::IfaceRoles {
    vec![(name.to_string(), IfaceRole::Wifi)]
}

/// What [`follow`] did on the run list `list` until its second open (see [`until_open`]).
fn until_second_open<'a>(
    list: &'a hot_add::IfaceList,
    opened: impl FnMut(usize) -> Result<HotAdd<'a>, OpenError>,
) -> (Vec<Vec<String>>, Vec<EventKind>, Vec<Duration>) {
    until_open(list, 2, opened)
}

/// What [`follow`] did on the run list `list` until its open number `last`: the names given to
/// each open, the stored events, and the pauses. `opened(n)` is open `n` (from 1). The run also
/// stops after 100 looks at the stop request, so a reader that never opens again cannot hang the
/// test.
fn until_open<'a>(
    list: &'a hot_add::IfaceList,
    last: usize,
    mut opened: impl FnMut(usize) -> Result<HotAdd<'a>, OpenError>,
) -> (Vec<Vec<String>>, Vec<EventKind>, Vec<Duration>) {
    let (opens, mut stored, pauses, looks) = (RefCell::new(Vec::new()), Vec::new(), RefCell::new(Vec::new()), Cell::new(0));
    let open = |now: &[(String, IfaceRole)]| {
        opens.borrow_mut().push(now.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
        let n = opens.borrow().len();
        opened(n)
    };
    let stop = || {
        looks.set(looks.get() + 1);
        opens.borrow().len() == last || looks.get() > 100
    };
    follow(|| list.get(), open, |e| stored.push(e), |d| pauses.borrow_mut().push(d), stop);
    (opens.into_inner(), stored, pauses.into_inner())
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|n| n.to_string()).collect()
}

/// A path added while the reader runs is in the journal filter of the next open: the reader opens
/// again at once, with no `gap` and no pause (merge fix of 0423 + 0457).
#[test]
fn a_path_added_while_the_journal_is_read_is_in_the_filter_of_the_next_open() {
    let list = hot_add::IfaceList::new(wifi("wlo1"));
    let (opens, stored, pauses) = until_second_open(&list, |n| Ok(at_tail(&list, if n == 1 { vec![wifi("eth0")] } else { Vec::new() })));
    assert_eq!(opens, [names(&["wlo1"]), names(&["wlo1", "eth0"])]);
    assert_eq!((stored, pauses), (Vec::new(), Vec::new()), "no gap, no not_seen, no pause");
}

/// Two paths added within one poll are one new open with both.
#[test]
fn two_paths_added_in_one_poll_are_one_new_open() {
    let list = hot_add::IfaceList::new(wifi("wlo1"));
    let adds = |n| if n == 1 { vec![wifi("eth0"), wifi("eth1")] } else { Vec::new() };
    let (opens, stored, _) = until_second_open(&list, |n| Ok(at_tail(&list, adds(n))));
    assert_eq!(opens, [names(&["wlo1"]), names(&["wlo1", "eth0", "eth1"])]);
    assert_eq!(stored, []);
}

/// A path added while the reader is behind a burst: the reader reads the backlog to the tail
/// first, then opens again. A firmware restart of `wlo1` at entry 8 000 of 10 000 is stored with
/// its `driver_reset` (0474 r2 f1).
#[test]
fn a_path_added_while_the_reader_is_behind_opens_again_only_at_the_tail() {
    let list = hot_add::IfaceList::new(wifi("wlo1"));
    let (opens, stored, pauses) = until_second_open(&list, |n| {
        let behind = HotAdd { backlog: 10_000, hit: Some(8_000), ..at_tail(&list, vec![wifi("eth0")]) };
        Ok(if n == 1 { behind } else { at_tail(&list, Vec::new()) })
    });
    assert_eq!(opens, [names(&["wlo1"]), names(&["wlo1", "eth0"])]);
    assert_eq!((stored, pauses), (restart(), Vec::new()));
}

/// A path added during a poll that reached its entry bound: the CPU pause, then the rest of the
/// backlog to the tail (a last step of exactly `STEP` entries is still behind; the hit at the last
/// entry is stored), then the new open.
#[test]
fn a_path_added_during_a_full_backlog_opens_again_at_the_tail_after_the_pause() {
    let list = hot_add::IfaceList::new(wifi("wlo1"));
    let (opens, stored, pauses) = until_second_open(&list, |n| {
        let full = HotAdd { full: true, backlog: 3 * STEP, hit: Some(3 * STEP - 1), ..at_tail(&list, vec![wifi("eth0")]) };
        Ok(if n == 1 { full } else { at_tail(&list, Vec::new()) })
    });
    assert_eq!(opens, [names(&["wlo1"]), names(&["wlo1", "eth0"])]);
    assert_eq!((stored, pauses), (restart(), vec![limits::BUSY]));
}

/// A path added while the journal cannot be read waits for the next try after `RETRY`: one try a
/// pause, no storm of opens.
#[test]
fn a_path_added_while_the_journal_cannot_be_read_is_in_the_next_try() {
    let list = hot_add::IfaceList::new(wifi("wlo1"));
    let opened = |n| {
        if n == 1 {
            list.add_new(wifi("eth0"));
        }
        Err(denied())
    };
    let (opens, stored, pauses) = until_second_open(&list, opened);
    assert_eq!(opens, [names(&["wlo1"]), names(&["wlo1", "eth0"])]);
    assert_eq!(stored, [EventKind::LogFact(LogFact::not_seen(LogNotSeen::Permission))]);
    assert_eq!(pauses, [limits::RETRY], "one try a pause");
}

/// Task 0467 (0463 review f1): an open that works clears the `not_seen` flag. A second outage of
/// the journal (open fails, open works, hot add, open fails) says `not_seen` again.
#[test]
fn a_second_outage_after_a_working_open_says_not_seen_again() {
    let list = hot_add::IfaceList::new(wifi("wlo1"));
    let (opens, stored, _) = until_open(&list, 3, |n| if n == 2 { Ok(at_tail(&list, vec![wifi("eth0")])) } else { Err(denied()) });
    assert_eq!(opens, [names(&["wlo1"]), names(&["wlo1"]), names(&["wlo1", "eth0"])], "fail, work, fail");
    let not_seen = EventKind::LogFact(LogFact::not_seen(LogNotSeen::Permission));
    assert_eq!(stored, [not_seen.clone(), not_seen], "each outage says not_seen");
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
