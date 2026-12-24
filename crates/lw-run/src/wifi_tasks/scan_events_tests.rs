//! Task 0825: the scan listener after a reload of the Wi-Fi driver. The rows follow the state table of the task:
//! what the tick stores for each path while the group is closed, and after it is open again.

use super::*;
use crate::config::Config;
use crate::fs_network_facts::ctx_on;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use wifi::ScanEdge;

const MS: u64 = 1_000_000;
/// The receives of 500 ms after an open until the scans are known: 15 s for a scan, 1.9 s for the longest tick.
const WAIT: u32 = 34;

/// The kernel side: the index of the two paths, and the one group with its members.
#[derive(Clone)]
struct Kernel(Rc<State>);

struct State {
    wlo1: Cell<IfaceIndex>,
    wlx9: Cell<IfaceIndex>,
    /// The socket of the listener is in the group. A reload ends it without an error.
    member: Cell<bool>,
    /// The messages that wait in the socket.
    queue: RefCell<VecDeque<ScanEvent>>,
    opens: Cell<u32>,
    /// How many opens the kernel refuses from now on.
    refuses: Cell<u32>,
    /// Reads of the index of `wlo1`.
    reads: Cell<u32>,
}

const K: fn(u32) -> IfaceIndex = IfaceIndex::Known;

impl Kernel {
    fn new(wlo1: IfaceIndex, wlx9: IfaceIndex) -> Self {
        let (wlo1, wlx9) = (Cell::new(wlo1), Cell::new(wlx9));
        let (queue, opens, refuses, reads) = (RefCell::default(), Cell::new(0), Cell::new(0), Cell::new(0));
        Self(Rc::new(State { wlo1, wlx9, member: Cell::new(false), queue, opens, refuses, reads }))
    }
    fn set(&self, wlo1: IfaceIndex, wlx9: IfaceIndex) {
        self.0.wlo1.set(wlo1);
        self.0.wlx9.set(wlx9);
    }
    /// Another index for each path, and each open socket leaves the group.
    fn reload(&self, wlo1: IfaceIndex, wlx9: IfaceIndex) {
        self.0.member.set(false);
        self.set(wlo1, wlx9);
    }
    fn index(&self) -> impl Fn(&str) -> IfaceIndex + use<> {
        let k = self.clone();
        move |name| {
            if name != "wlo1" {
                return k.0.wlx9.get();
            }
            k.0.reads.set(k.0.reads.get() + 1);
            k.0.wlo1.get()
        }
    }
    fn open(&self) -> anyhow::Result<()> {
        self.0.opens.set(self.0.opens.get() + 1);
        if self.0.refuses.get() > 0 {
            self.0.refuses.set(self.0.refuses.get() - 1);
            anyhow::bail!("refused");
        }
        self.0.member.set(true);
        self.0.queue.borrow_mut().clear();
        Ok(())
    }
    /// The kernel sends a scan start: only a member gets it.
    fn scan(&self, ifindex: u32) {
        self.send(ifindex, ScanEdge::Start);
    }
    fn send(&self, ifindex: u32, edge: ScanEdge) {
        if self.0.member.get() {
            self.0.queue.borrow_mut().push_back(ScanEvent { ifindex, edge });
        }
    }
}

impl GroupSource for Kernel {
    type Event = ScanEvent;
    fn next_events(&mut self) -> anyhow::Result<Option<Vec<ScanEvent>>> {
        Ok(self.0.queue.borrow_mut().pop_front().map(|ev| vec![ev]))
    }
    fn reopen(&mut self) -> anyhow::Result<()> {
        self.open()
    }
}

/// A run with the paths `wlo1` and `wlx9`, and its listener. The time goes on 500 ms with each receive.
struct Run<I> {
    ctx: Ctx,
    kernel: Kernel,
    listener: Option<Listener<I, Kernel>>,
    now_ms: Cell<u64>,
}

/// The time of the first open.
const START_MS: u64 = 100_000;

/// A run whose scans are known.
async fn run(dir: &std::path::Path, wlo1: IfaceIndex, wlx9: IfaceIndex) -> (Run<impl Fn(&str) -> IfaceIndex + use<>>, watch::Sender<bool>) {
    let (mut r, stop) = just_open(dir, wlo1, wlx9).await;
    r.receives(WAIT);
    (r, stop)
}

async fn just_open(
    dir: &std::path::Path,
    wlo1: IfaceIndex,
    wlx9: IfaceIndex,
) -> (Run<impl Fn(&str) -> IfaceIndex + use<>>, watch::Sender<bool>) {
    let mut cfg = Config::default();
    (cfg.intervals.probe_ms, cfg.intervals.probe_timeout_ms) = (1000, 900);
    let (ctx, stop) = ctx_on(dir, &["eth0"], cfg).await;
    ctx.ifaces.add_new(["wlo1", "wlx9"].map(|n| (n.to_string(), IfaceRole::Wifi)).into());
    let kernel = Kernel::new(wlo1, wlx9);
    let listener = start(&ctx, kernel.index(), || kernel.open().map(|()| kernel.clone()), |_| false, || START_MS * MS);
    (Run { ctx, kernel, listener, now_ms: Cell::new(START_MS) }, stop)
}

impl<I: Fn(&str) -> IfaceIndex> Run<I> {
    /// One receive of `ms`. An error ends the listener, as in the task.
    fn receive(&mut self, ms: u64) {
        self.now_ms.set(self.now_ms.get() + ms);
        let now = self.now_ms.get() * MS;
        let end = self.listener.as_mut().map(|l| l.round(&self.ctx, || now));
        if end.is_some_and(|e| e.is_err()) {
            self.listener = None;
        }
    }
    /// The same run with the next listener.
    fn with<J>(&self, listener: Listener<J, Kernel>) -> Run<J> {
        Run { ctx: self.ctx.clone(), kernel: self.kernel.clone(), listener: Some(listener), now_ms: self.now_ms.clone() }
    }
    fn receives(&mut self, n: u32) {
        (0..n).for_each(|_| self.receive(500));
    }
    /// What a tick of 900 ms that ends now stores as `scan_external` of `wlo1` and `wlx9`. Outer None: not known.
    fn tick(&self) -> [Option<Option<bool>>; 2] {
        let to = Duration::from_millis(self.now_ms.get());
        let scans = self.ctx.scans.of_tick(to - Duration::from_millis(900), to);
        ["wlo1", "wlx9"].map(|w| scans.of(w))
    }
}

impl<I: Fn(&str) -> IfaceIndex> Run<I> {
    /// After an open: no tick has a certain value for a path until the wait is over, and then there is no scan.
    fn not_known_then_quiet(&mut self, case: &str) {
        for n in 1..WAIT {
            self.receive(500);
            assert_eq!(self.tick(), [NOT_KNOWN, NOT_KNOWN], "{case}: receive {n} after the open");
        }
        self.receive(500);
        assert_eq!(self.tick(), [QUIET, QUIET], "{case}");
    }
}

/// No scan; a scan of another program.
const QUIET: Option<Option<bool>> = Some(None);
const SCAN: Option<Option<bool>> = Some(Some(true));
const NOT_KNOWN: Option<Option<bool>> = None;
/// Our own scan.
const OURS: Option<Option<bool>> = Some(Some(false));

/// Done when 1, I2: the group is opened again on a silent source, the time between is "not known", and the next
/// scan reaches the tick.
#[tokio::test]
async fn a_new_index_on_a_silent_source_opens_the_group_again() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.receives(4);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (1, [QUIET, QUIET]));
    r.kernel.reload(K(8), K(9));
    r.kernel.scan(8); // nobody hears it
    r.receive(500);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (2, [NOT_KNOWN, NOT_KNOWN]), "the scan on wlo1 was not heard");
    r.not_known_then_quiet("a reload");
    r.kernel.scan(9);
    r.receive(20);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (2, [QUIET, SCAN]));
}

/// H1, H4: (case, the index of `wlo1` and `wlx9` in each second, the count of the opens after them, what the tick
/// stores in the last of these seconds). A scan on `wlx9` is open at the start.
#[tokio::test]
async fn each_change_of_an_index_has_its_state() {
    let dir = tempfile::tempdir().unwrap();
    let gone = IfaceIndex::Gone;
    type Row<'a> = (&'a str, &'a [[IfaceIndex; 2]], u32, [Option<Option<bool>>; 2]);
    let rows: [Row; 9] = [
        ("no change", &[[K(3), K(4)]], 1, [QUIET, SCAN]),
        ("one adapter away: the other path goes on", &[[K(3), gone]], 1, [QUIET, NOT_KNOWN]),
        ("away, then back", &[[K(3), gone], [K(3), K(9)]], 2, [NOT_KNOWN, NOT_KNOWN]),
        ("only one gets a new index", &[[K(3), K(9)]], 2, [NOT_KNOWN, NOT_KNOWN]),
        ("a reload, both away", &[[gone, gone]], 1, [NOT_KNOWN, NOT_KNOWN]),
        ("a reload, one is back", &[[gone, gone], [K(8), gone]], 2, [NOT_KNOWN, NOT_KNOWN]),
        ("two changes, each with a look", &[[K(3), K(8)], [K(3), K(9)]], 3, [NOT_KNOWN, NOT_KNOWN]),
        ("the old index goes to the other path", &[[K(4), K(9)]], 2, [NOT_KNOWN, NOT_KNOWN]),
        ("unreadable is no new index", &[[K(3), IfaceIndex::Unreadable]], 1, [QUIET, SCAN]),
    ];
    for (case, seconds, opens, want) in rows {
        let (mut r, _stop) = run(&dir.path().join(case), K(3), K(4)).await;
        r.receives(2);
        r.kernel.scan(4);
        r.receives(2);
        assert_eq!(r.tick(), [QUIET, SCAN], "{case}");
        for [wlo1, wlx9] in seconds {
            r.kernel.set(*wlo1, *wlx9);
            r.receives(2);
        }
        assert_eq!((r.kernel.0.opens.get(), r.tick()), (opens, want), "{case}");
        // The next scan of each path reaches the tick, and only its own path.
        r.receives(WAIT);
        if let Some(idx) = r.kernel.0.wlx9.get().known() {
            r.receives(30); // the scan at the start of the row is over
            assert_eq!(r.tick(), [QUIET, QUIET], "{case}");
            r.kernel.scan(idx);
            r.receive(20);
            assert_eq!(r.tick(), [QUIET, SCAN], "{case}");
        }
        assert_eq!(r.kernel.0.opens.get(), opens, "{case}: no open without a new index");
    }
}

/// An event of an index that no path has: the names are read at once, not at the next look.
#[tokio::test]
async fn a_scan_of_a_new_index_has_its_path_before_the_look() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.receives(2);
    r.kernel.set(K(3), K(9));
    r.kernel.scan(9);
    r.receive(20);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (1, [QUIET, SCAN]));
}

/// H1: two changes before one look are one open.
#[tokio::test]
async fn two_changes_before_the_look_are_one_open() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.receives(2);
    r.kernel.reload(K(6), K(7));
    r.kernel.reload(K(8), K(9));
    r.receives(WAIT + 1); // the look, then the wait
    r.kernel.scan(8);
    r.receive(20);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (2, [SCAN, QUIET]));
}

/// H4: a scan of the adapter that is away is no scan of the path that has its index now.
#[tokio::test]
async fn an_open_scan_does_not_go_to_the_path_that_gets_the_index() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.receives(2);
    r.kernel.scan(4);
    r.receive(20);
    assert_eq!(r.tick(), [QUIET, SCAN]);
    r.kernel.send(4, ScanEdge::End);
    r.receive(20);
    r.kernel.scan(4);
    r.receive(20);
    r.kernel.reload(K(4), K(9));
    r.receive(500);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (2, [NOT_KNOWN, NOT_KNOWN]), "one scan ended, and one is open");
    r.receives(WAIT);
    assert_eq!(r.tick(), [QUIET, QUIET]);
    // A scan that starts in the wait and still runs after it is a scan of the new adapter.
    r.kernel.reload(K(5), K(4));
    r.receives(WAIT - 10);
    r.kernel.scan(4);
    r.receive(20);
    r.receives(11);
    assert_eq!(r.tick(), [QUIET, SCAN]);
}

/// H2: an open that is refused is never "no scan", and the listener works after the first open that is not.
#[tokio::test]
async fn a_refused_open_is_not_known_until_an_open_works() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.receives(2);
    r.kernel.reload(K(8), K(9));
    r.kernel.0.refuses.set(1);
    r.receive(500);
    assert!(r.listener.is_none(), "the listener ends, and its supervisor starts it again");
    assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN]);
    // Four more tries fail, one each minute.
    r.kernel.0.refuses.set(4);
    let slept = RefCell::new(Vec::new());
    let sleep = |d| {
        assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN], "after {} refused tries", slept.borrow().len() + 1);
        slept.borrow_mut().push(d);
        false
    };
    let again = start(&r.ctx, r.kernel.index(), || r.kernel.open().map(|()| r.kernel.clone()), sleep, || r.now_ms.get() * MS);
    assert_eq!(*slept.borrow(), [group::limits::RETRY_OPEN; 4]);
    drop(slept);
    let l = again.expect("the fifth open works");
    let mut r = r.with(l);
    r.receives(WAIT);
    r.kernel.scan(9);
    r.receive(20);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (7, [QUIET, SCAN]));
    r.listener = None;
    assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN], "a listener that ended hears nothing");
    // The kernel refuses always: the stop request ends the tries.
    r.kernel.0.refuses.set(u32::MAX);
    assert!(start(&r.ctx, r.kernel.index(), || r.kernel.open().map(|()| r.kernel.clone()), |_| true, || 0).is_none());
    assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN]);
}

/// H3: a scan event of `wlo1` each 20 ms, so no receive gives nothing. `wlx9` gets a new index.
#[tokio::test]
async fn a_flow_of_messages_does_not_delay_the_look() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.receives(2);
    let flow = |r: &mut Run<_>, ms: u64| {
        for _ in 0..ms / 20 {
            r.kernel.scan(3);
            r.receive(20);
        }
    };
    r.kernel.0.reads.set(0);
    flow(&mut r, 2_000);
    assert_eq!((r.kernel.0.opens.get(), r.kernel.0.reads.get()), (1, 4), "one look each 500 ms");
    r.kernel.set(K(3), K(9));
    flow(&mut r, 500);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (1, [NOT_KNOWN, NOT_KNOWN]), "what waits in the socket is read first");
    flow(&mut r, 500);
    assert_eq!(r.kernel.0.opens.get(), 2, "after one period, also without a pause");
    flow(&mut r, 17_000);
    r.kernel.scan(9);
    r.receive(20);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (2, [SCAN, SCAN]));
}

/// Review 0825 f1: `wlx9` scans and stays, `wlo1` gets a new index. The end of the scan comes while the group is opened.
#[tokio::test]
async fn an_end_that_is_lost_in_the_open_is_no_scan_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.kernel.scan(4);
    r.receive(20);
    assert_eq!(r.tick(), [QUIET, SCAN]);
    r.kernel.set(K(8), K(4));
    r.receive(500); // the open: the end comes before the new socket is in the group
    r.not_known_then_quiet("the end is lost");
}

/// Review 0825 f1, f3: a scan of the new adapter begins before the open and runs for 14 s.
#[tokio::test]
async fn a_start_that_is_lost_in_the_open_is_not_no_scan() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.kernel.reload(K(8), K(9));
    r.kernel.scan(9); // nobody hears it
    r.receive(500);
    for ms in (500..=14_000).step_by(500) {
        r.receive(500);
        assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN], "the scan runs, {ms} ms after the open");
    }
    r.kernel.send(9, ScanEdge::End);
    r.receive(20);
    assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN], "an end without a start");
    r.receives(6);
    assert_eq!(r.tick(), [QUIET, QUIET]);
}

/// Review 0825 f1, f2: the open is refused in a scan, and the scan ends before the next listener is there.
#[tokio::test]
async fn a_scan_before_a_refused_open_is_not_known_in_the_next_listener() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.kernel.scan(4);
    r.receive(20);
    r.kernel.set(K(8), K(4));
    r.kernel.0.refuses.set(1);
    r.receive(500);
    assert!(r.listener.is_none());
    r.receives(2); // the supervisor waits 1 s
    let next = start(&r.ctx, r.kernel.index(), || r.kernel.open().map(|()| r.kernel.clone()), |_| false, || r.now_ms.get() * MS);
    let mut r = r.with(next.unwrap());
    assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN], "the time before the start");
    r.not_known_then_quiet("the next listener");
}

/// Review 0825 f3: the session starts in the middle of a scan. Its start was before the open, so nobody heard it.
#[tokio::test]
async fn a_session_that_starts_in_a_scan_does_not_say_no_scan() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = just_open(dir.path(), K(3), K(4)).await;
    assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN]);
    r.not_known_then_quiet("the first open");
}

/// Review 0825 r2 f1: only "no scan" is not known after an open. A scan of another program that starts 1 s after it is
/// known at once, after the first open of a session and after a later one.
#[tokio::test]
async fn an_external_scan_that_starts_after_an_open_is_known_at_once() {
    let dir = tempfile::tempdir().unwrap();
    for case in ["the first open", "a later open"] {
        let (mut r, _stop) = just_open(&dir.path().join(case), K(3), K(4)).await;
        let idx = if case == "a later open" { 9 } else { 4 };
        if idx == 9 {
            r.receives(WAIT);
            r.kernel.reload(K(8), K(9));
            r.receive(500);
        }
        r.receives(2);
        r.kernel.scan(idx);
        r.receive(20);
        assert_eq!(r.tick(), [NOT_KNOWN, SCAN], "{case}");
        r.receives(4);
        r.kernel.send(idx, ScanEdge::End);
        r.receive(20);
        assert_eq!(r.tick(), [NOT_KNOWN, SCAN], "{case}: the scan ended in this tick");
        r.receives(2);
        assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN], "{case}: after the end");
    }
}

impl<I> Run<I> {
    /// Our scan thread triggers a scan on `wlx9`, and the kernel starts it.
    fn own_scan(&self, ifindex: u32) {
        self.ctx.scans.own_trigger("wlx9", Duration::from_millis(self.now_ms.get()));
        self.kernel.scan(ifindex);
    }
}

/// Review 0825 r2 f2: the end of an external scan is lost in the open. Our scan starts less than 15 s after its start.
#[tokio::test]
async fn our_scan_after_a_lost_end_is_not_external() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.kernel.scan(4);
    r.receive(20);
    r.kernel.set(K(8), K(4));
    r.receive(500); // the open: the end comes before the new socket is in the group
    r.receives(26);
    r.own_scan(4);
    r.receive(20);
    r.receives(WAIT - 26);
    assert_eq!(r.tick(), [QUIET, OURS]);
}

/// Review 0825 r2: a scan of ours in the wait is no proof that no other program scans.
#[tokio::test]
async fn our_scan_in_the_wait_is_not_external_and_not_no_scan() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = just_open(dir.path(), K(3), K(4)).await;
    r.receives(2);
    r.own_scan(4);
    r.receive(20);
    assert_eq!(r.tick(), [NOT_KNOWN, NOT_KNOWN]);
    // Another program starts in our scan: it is known.
    r.kernel.scan(4);
    r.receive(20);
    assert_eq!(r.tick(), [NOT_KNOWN, SCAN]);
}

/// Review 0825 r2 f3: the second open comes 5 s after the first one.
#[tokio::test]
async fn an_open_in_the_wait_starts_the_wait_again() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = just_open(dir.path(), K(3), K(4)).await;
    r.receives(10);
    r.kernel.reload(K(8), K(9));
    r.receive(500);
    assert_eq!(r.kernel.0.opens.get(), 2);
    r.not_known_then_quiet("the second open");
}

/// Review 0825 r1 f6: the name of `wlx9` is away for one look and comes back with the same index. Its scan runs on.
#[tokio::test]
async fn a_name_that_comes_back_with_its_index_keeps_its_scan() {
    let dir = tempfile::tempdir().unwrap();
    let (mut r, _stop) = run(dir.path(), K(3), K(4)).await;
    r.kernel.scan(4);
    r.receive(20);
    r.kernel.set(K(3), IfaceIndex::Gone);
    r.receives(2);
    assert_eq!(r.tick(), [QUIET, NOT_KNOWN]);
    r.kernel.set(K(3), K(4));
    r.receives(2);
    assert_eq!((r.kernel.0.opens.get(), r.tick()), (1, [QUIET, SCAN]));
}
