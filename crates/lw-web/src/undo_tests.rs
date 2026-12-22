//! The undo of a new measurement at home (task 0573, docs/design/home-mode.md §8 item 7) at the routes, with a
//! paused clock and the run loop in the hand of the test. The state table is in the task file
//! `tasks/0573-undo-in-place-of-the-dialog-at-home.md`. Documentation values only.

use super::everyone_tests::token_file;
use super::everyone_tests::world::*;
use super::test_keys::*;
use super::test_util::{AUTH, TOK, example_site, json};
use super::*;
use crate::control::{Command, Reply, SessionRequest};
use crate::model::{HomeFacts, PeerRoute};
use futures::StreamExt as _;
use lw_config::home;
use serde_json::Value;
use std::path::Path;
use std::sync::{Condvar, Mutex};
use tokio::sync::mpsc;
use tokio::time::{advance, timeout};
use tower_service::Service as _;

const SWITCH: &str = "/api/control/session";
const CANCEL: &str = "/api/control/cancel";
const UNDO: &str = r#"{"point":"Office desk","label":"night 4","note":"door open","undo":true}"#;
const PLAIN: &str = r#"{"point":"Office desk"}"#;
/// No header: a device that gets in by "everyone", or nobody.
const NO_KEY: &str = "X-None: 1";

/// A change of the host of [`World`].
type Network = fn(&mut World);

/// `s` seconds, as a part of the limits: the 5 s of the undo, the 10 s between two switches.
fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(s)
}

/// Moves the paused clock, and lets each task that is ready then run.
async fn pass(s: f64) {
    advance(secs(s)).await;
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
}

struct Host {
    st: AppState,
    dir: tempfile::TempDir,
    /// The end of the run loop.
    commands: mpsc::Receiver<Command>,
    stop: watch::Sender<bool>,
}

impl Host {
    fn new(w: &World) -> Self {
        Self::with_token_file(w, false)
    }

    fn with_token_file(w: &World, in_file: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let file = in_file.then(|| {
            std::fs::write(dir.path().join("token"), TOK).unwrap();
            token_file(dir.path())
        });
        let (ctl, commands) = crate::control::channel();
        let (stop, stop_rx) = watch::channel(false);
        let st = AppState { control: Some(ctl), stop: stop_rx, ..w.server_with(dir.path(), file) };
        Self { st, dir, commands, stop }
    }

    async fn ask(&self, who: &str, line: (&str, &str), body: &str) -> (u16, Value) {
        let got = ask(&self.st, DEVICE, line, &[who], body).await;
        (got.code, serde_json::from_str(&got.body).unwrap_or(Value::String(got.body)))
    }

    async fn post(&self, who: &str, body: &str) -> (u16, Value) {
        self.ask(who, ("POST", SWITCH), body).await
    }

    /// Asks for a switch with an undo and gives its id.
    async fn undo(&self, who: &str) -> u64 {
        let (code, v) = self.post(who, UNDO).await;
        assert_eq!(code, 202, "{v}");
        assert_eq!((&v["state"], &v["left_ms"], &v["point"]), (&"waits".into(), &5000.into(), &"Office desk".into()), "{v}");
        v["id"].as_u64().unwrap()
    }

    async fn cancel(&self, who: &str, id: u64) -> (u16, Value) {
        self.ask(who, ("POST", CANCEL), &format!(r#"{{"id":{id}}}"#)).await
    }

    /// `undo` of `GET /api/control`.
    async fn seen(&self, who: &str) -> Option<Value> {
        let (code, v) = self.ask(who, ("GET", "/api/control"), "").await;
        assert_eq!(code, 200, "{v}");
        v.get("undo").cloned()
    }

    /// The state of the switch; "none" when there is no switch.
    fn state(&self) -> String {
        let state = self.st.switches.view().map(|s| serde_json::to_value(s.state).unwrap());
        state.as_ref().and_then(Value::as_str).unwrap_or("none").into()
    }

    /// Waits for the end of `state`: the last look at the rules asks the kernel on another thread.
    async fn after(&self, state: &str) -> String {
        let mut changes = self.st.switches.changes();
        while self.state() == state {
            timeout(secs(1.0), changes.changed()).await.unwrap_or_else(|_| panic!("still {state}")).unwrap();
        }
        self.state()
    }

    /// The switch that the run loop got.
    fn command(&mut self) -> Option<(SessionRequest, Reply)> {
        let Command::StartSession { req, reply } = self.commands.try_recv().ok()?;
        Some((req, reply))
    }

    /// Answers the switch that waits in the run loop.
    async fn answer(&mut self, answer: Result<String, String>) -> String {
        self.command().expect("the run loop has a switch").1.send(answer).unwrap();
        self.after("starts").await
    }
}

fn tasks() -> usize {
    tokio::runtime::Handle::current().metrics().num_alive_tasks()
}

/// The key does not matter for "everyone"; the keys work without it.
fn keys_only() -> World {
    World::with(|w| w.record.everyone_for = None)
}

// ---------- the good way ----------

/// Rows 1, 9 and 16 of the table: the request is over (its page can be closed) and nothing else happens.
#[tokio::test(start_paused = true)]
async fn a_switch_starts_after_5_s_without_its_page() {
    for who in [with(LAPTOP), AUTH.to_string(), with(TOK), NO_KEY.into()] {
        let mut h = Host::new(&World::new());
        let id = h.undo(&who).await;
        pass(4.9).await;
        assert!(h.command().is_none(), "{who}: too early");
        for other in [&with(LAPTOP), &NO_KEY.to_string()] {
            let v = h.seen(other).await.unwrap();
            assert_eq!(v["available"], true, "{who}: {v}");
            assert_eq!((v["switch"]["id"].as_u64(), v["switch"]["left_ms"].as_u64()), (Some(id), Some(100)), "{who}: {v}");
        }
        pass(0.1).await;
        assert_eq!(h.after("waits").await, "starts", "{who}");
        let (req, reply) = h.command().expect("the switch starts");
        let want = SessionRequest { point: Some("Office desk".into()), label: Some("night 4".into()), note: Some("door open".into()) };
        assert_eq!(req, want, "{who}");
        reply.send(Ok("new-1".into())).unwrap();
        assert_eq!(h.after("starts").await, "started", "{who}");
        assert!(h.command().is_none(), "{who}: one switch");
    }
}

/// The 10 s count from the start, and a cancelled switch does not use them.
#[tokio::test(start_paused = true)]
async fn the_limit_counts_from_the_start() {
    let key = with(LAPTOP);
    for next in [UNDO, PLAIN] {
        let mut h = Host::new(&World::new());
        h.undo(&key).await;
        pass(5.0).await;
        h.after("waits").await;
        assert_eq!(h.answer(Ok("new-1".into())).await, "started");
        pass(9.8).await;
        assert_eq!(h.post(&key, next).await.0, 429, "{next}: before 15 s");
        pass(0.2).await;
        // A plain switch gets its answer from the run loop, so only the place is asked here.
        assert!(h.st.switches.take().is_ok(), "{next}: at 15 s");
        // A switch without an undo uses the limit at once, as before.
        pass(9.9).await;
        let (code, v) = h.post(&key, next).await;
        assert_eq!((code, v["error"].as_str()), (429, Some("wait 1 s before the next switch")), "{next}");
        pass(0.1).await;
        let id = h.undo(&key).await;
        assert_eq!(h.cancel(&key, id).await.0, 200);
        h.undo(&key).await;
    }
}

/// A request without `undo` is as before in each network: no wait, the answer of the run loop, the same limit.
#[tokio::test(start_paused = true)]
async fn a_request_without_undo_does_not_wait() {
    let networks: [(&str, Network); 3] =
        [("home", |_| {}), ("away", |w| w.eth().gateway_mac = Some(OTHER_ROUTER.into())), ("off", |w| w.record = w.record.turned_off())];
    let answers = [(Ok("new-1".to_string()), 200, "session"), (Err("no space".to_string()), 500, "error")];
    for (network, change) in networks {
        for (answer, code, field) in answers.clone() {
            let mut h = Host::new(&World::with(change));
            let (key, body) = (with(LAPTOP), r#"{"point":"Office desk","undo":false}"#);
            let (st, headers) = (h.st.clone(), [key.as_str()]);
            let post = ask(&st, DEVICE, ("POST", SWITCH), &headers, body);
            let run = async {
                let Some(Command::StartSession { reply, .. }) = h.commands.recv().await else { panic!("no command") };
                reply.send(answer.clone()).unwrap();
            };
            // On the paused clock any wait is longer than this.
            let done = timeout(Duration::from_millis(1), futures::future::join(post, run)).await;
            let (got, ()) = done.unwrap_or_else(|_| panic!("{network}: it waits"));
            assert_eq!(got.code, code, "{network}: {}", got.body);
            assert_eq!(json(&got.body)[field], answer.clone().unwrap_or_else(|e| e), "{network}");
            assert_eq!(h.state(), "none", "{network}");
            pass(9.9).await;
            assert_eq!(h.post(&key, PLAIN).await.0, 429, "{network}");
        }
    }
}

// ---------- the refusals of a new request ----------

/// Rows 2 and 3: nothing waits, and a wrong body is refused at once, before the question of the network.
#[tokio::test(start_paused = true)]
async fn undo_needs_the_home_network_and_a_right_body() {
    let networks: [(&str, bool, Network); 5] = [
        ("home", true, |_| {}),
        ("off", false, |w| w.record = w.record.turned_off()),
        ("unknown", false, |w| w.eth().gateway_mac = None),
        ("away", false, |w| w.eth().gateway_mac = Some(OTHER_ROUTER.into())),
        ("no facts", false, |w| w.facts = HomeFacts::default()),
    ];
    let key = with(LAPTOP);
    for (case, home, change) in networks {
        let mut w = keys_only();
        change(&mut w);
        let mut h = Host::new(&w);
        h.st.site = Some(example_site());
        let undo = h.seen(&key).await.unwrap();
        assert_eq!((undo["available"].as_bool(), undo.get("switch")), (Some(home), None), "{case}");
        for body in [
            r#"{"point":"B9/F1/R1","undo":true}"#,
            r#"{"label":"a\u0007b","undo":true}"#,
            r#"{"undo":true,"x":1}"#,
            r#"{"undo":"yes"}"#,
            r#"{"undo":null}"#,
        ] {
            assert_eq!(h.post(&key, body).await.0, 400, "{case}: {body}");
        }
        assert_eq!(h.state(), "none", "{case}");
        let (code, v) = h.post(&key, r#"{"point":"B1/F2/K","undo":true}"#).await;
        assert_eq!(code, if home { 202 } else { 409 }, "{case}: {v}");
        assert_eq!(h.state(), if home { "waits" } else { "none" }, "{case}");
        pass(6.0).await;
        if home {
            h.after("waits").await;
        }
        assert_eq!(h.commands.try_recv().is_ok(), home, "{case}");
    }
}

/// Row 8: one switch waits at most, with or without an undo, and the first one goes on.
#[tokio::test(start_paused = true)]
async fn one_switch_waits_at_most() {
    let mut h = Host::new(&World::new());
    let id = h.undo(&with(LAPTOP)).await;
    for (who, body) in [(with(LAPTOP), UNDO), (with(LAPTOP), PLAIN), (NO_KEY.into(), UNDO), (AUTH.into(), PLAIN)] {
        let (code, v) = h.post(&who, body).await;
        assert_eq!((code, v["error"].as_str()), (409, Some("another switch is in progress")), "{who}: {body}");
    }
    assert_eq!(h.seen(AUTH).await.unwrap()["switch"]["id"], id);
    pass(5.0).await;
    assert_eq!(h.after("waits").await, "starts");
    assert_eq!(h.post(AUTH, UNDO).await.0, 409, "while it starts");
    assert_eq!(h.answer(Ok("new-1".into())).await, "started");
    assert!(h.command().is_none());
}

// ---------- the cancel ----------

/// Rows 4, 5 and 7: any browser of an owner cancels, also twice. The run loop hears nothing, so the running
/// session goes on. No task stays.
#[tokio::test(start_paused = true)]
async fn a_cancel_at_4_s_leaves_the_running_session() {
    for who in [with(LAPTOP), AUTH.to_string(), with(TOK), NO_KEY.into()] {
        let mut h = Host::new(&World::new());
        let before = tasks();
        let id = h.undo(&with(LAPTOP)).await;
        assert_eq!(tasks(), before + 1, "the wait");
        pass(4.0).await;
        assert_eq!(h.cancel(&who, id ^ 1).await.0, 409, "{who}: another id");
        assert_eq!(h.state(), "waits", "{who}");
        for press in ["first", "second"] {
            let (code, v) = h.cancel(&who, id).await;
            assert_eq!((code, &v["state"]), (200, &"cancelled".into()), "{who}: {press}");
        }
        assert_eq!(h.cancel(&with(LAPTOP), id).await.0, 200, "{who}: another browser");
        pass(10.0).await;
        assert!(h.command().is_none(), "{who}: the run loop got a command");
        assert_eq!((h.state().as_str(), tasks()), ("cancelled", before), "{who}");
    }
}

/// Row 6: too late. The answer says so, and the new session goes on.
#[tokio::test(start_paused = true)]
async fn a_cancel_after_the_start_stops_nothing() {
    let mut h = Host::new(&World::new());
    let (key, id) = (with(LAPTOP), h.undo(&with(LAPTOP)).await);
    pass(5.0).await;
    assert_eq!(h.after("waits").await, "starts");
    let late = (409, Value::from("the new measurement has already started"));
    let (code, v) = h.cancel(&key, id).await;
    assert_eq!((code, v["error"].clone()), late, "while it starts");
    assert_eq!(h.answer(Ok("new-1".into())).await, "started");
    let (code, v) = h.cancel(&key, id).await;
    assert_eq!((code, v["error"].clone()), late, "after the start");
    assert_eq!(h.state(), "started");
    assert!(h.command().is_none());
}

/// Row 17: the 5 s are over, but the last look at the rules still runs. The cancel wins, and it stays the winner.
#[tokio::test(start_paused = true)]
async fn a_cancel_at_the_moment_of_the_start_has_one_winner() {
    static HELD: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
    fn hold(on: bool) {
        *HELD.0.lock().unwrap() = on;
        HELD.1.notify_all();
    }
    fn slow(peer: SocketAddr, local: SocketAddr) -> Option<PeerRoute> {
        drop(HELD.1.wait_while(HELD.0.lock().unwrap(), |held| *held).unwrap());
        by_local(peer, local)
    }
    let mut h = Host::new(&World::with(|w| w.route = Some(slow)));
    let before = tasks();
    let id = h.undo(NO_KEY).await;
    hold(true);
    advance(secs(5.0)).await;
    // The clock stands still while the kernel is asked.
    while h.st.route_lookups.available_permits() == limits::ROUTE_LOOKUPS {
        assert_eq!(h.state(), "waits", "it started without a new look at the rules");
        tokio::task::yield_now().await;
    }
    let (code, _) = h.cancel(&with(LAPTOP), id).await;
    // Before the check: a failed one must not leave the thread that waits, else the test hangs.
    hold(false);
    assert_eq!(code, 200);
    pass(1.0).await;
    assert!(h.command().is_none(), "a cancelled switch started");
    assert_eq!((h.state().as_str(), tasks()), ("cancelled", before));
}

// ---------- the rule again at the end ----------

/// What happens in the 5 s.
type Change = fn(&AppState, &Path);

/// A row of [`the_rule_holds_again_at_the_end_of_the_wait`]: the case, who asked, the change, the state after.
type Row = (&'static str, String, Change, &'static str);

fn change_key(dir: &Path, change: fn(&mut Vec<GuestEntry>)) {
    let mut l = keys_in(dir);
    change(&mut l.entries);
    write_list(dir, &l);
}

fn change_home(dir: &Path, change: fn(&mut crate::model::HomeRecord)) {
    let mut r = in_file(dir);
    change(&mut r);
    home::write(&home::path(dir), &r).unwrap();
}

fn everyone_off(_: &AppState, dir: &Path) {
    change_home(dir, |r| r.everyone_for = None);
}

fn home_off(_: &AppState, dir: &Path) {
    change_home(dir, |r| *r = r.turned_off());
}

fn other_router(st: &AppState, _: &Path) {
    st.live.update(|s| s.home.paths.iter_mut().for_each(|p| p.gateway_mac = Some(OTHER_ROUTER.into())));
}

fn other_token(_: &AppState, dir: &Path) {
    std::fs::write(dir.join("token"), "anothertokenanothertoken").unwrap();
}

fn way_in_ends() -> Vec<Row> {
    let key = || with(LAPTOP);
    vec![
        ("the key is revoked", key(), |_, d| change_key(d, |l| l.retain(|e| e.name != "laptop")), "no_access"),
        ("the key ends by its date", key(), |_, d| change_key(d, |l| l[1].expires = "2026-01-01T00:00:00Z".into()), "no_access"),
        ("another key is revoked", key(), |_, d| change_key(d, |l| l.retain(|e| e.name == "laptop")), "starts"),
        ("the key file is not valid", key(), |_, d| std::fs::write(lw_config::guests::path(d), "x").unwrap(), "no_access"),
        ("the token changes: a key", key(), other_token, "no_access"),
        ("the token changes: a Bearer", AUTH.into(), other_token, "no_access"),
        ("the token changes: an old cookie", with(TOK), other_token, "no_access"),
        ("the token changes: no key", NO_KEY.into(), other_token, "no_access"),
        ("the old cookies end", with(TOK), |_, d| write_list(d, &GuestList { old_cookies_ended: true, ..keys_in(d) }), "no_access"),
        ("everyone ends", NO_KEY.into(), everyone_off, "no_access"),
        ("everyone ends, asked with a key", key(), everyone_off, "starts"),
        ("home mode ends, without a key", NO_KEY.into(), home_off, "no_access"),
        ("another router, without a key", NO_KEY.into(), other_router, "no_access"),
    ]
}

fn home_ends() -> Vec<Row> {
    let key = || with(LAPTOP);
    vec![
        ("nothing changes", key(), |_, _| {}, "starts"),
        ("nothing changes, an old cookie", with(TOK), |_, _| {}, "starts"),
        ("nothing changes, no key", NO_KEY.into(), |_, _| {}, "starts"),
        ("home mode ends", key(), home_off, "not_home"),
        ("another router", key(), other_router, "not_home"),
        ("another router, a Bearer", AUTH.into(), other_router, "not_home"),
        ("the facts are old", key(), |_, _| BOOT_NS.set(BOOT_NS.get() + 15_100_000_000), "not_home"),
        ("no facts", key(), |st, _| st.live.update(|s| s.home = HomeFacts::default()), "not_home"),
    ]
}

/// Rows 10 to 13: each change alone, just before the end. The limit is free after a switch that did not start.
#[tokio::test(start_paused = true)]
async fn the_rule_holds_again_at_the_end_of_the_wait() {
    for (case, who, change, want) in way_in_ends().into_iter().chain(home_ends()) {
        // While everyone is let in, an old cookie is not looked at.
        let world = if who == with(TOK) { keys_only() } else { World::new() };
        let mut h = Host::with_token_file(&world, true);
        h.undo(&who).await;
        pass(4.9).await;
        change(&h.st, h.dir.path());
        pass(0.1).await;
        assert_eq!(h.after("waits").await, want, "{case}");
        assert_eq!(h.command().is_some(), want == "starts", "{case}: the run loop");
        assert_eq!(h.st.switches.take().is_ok(), want != "starts", "{case}: the limit");
    }
}

/// Row 14: the service stops. Nothing starts and no task stays, before and after the end of the wait.
#[tokio::test(start_paused = true)]
async fn a_stop_of_the_service_drops_the_switch() {
    for (wait, state) in [(1.0, "waits"), (5.5, "starts")] {
        let mut h = Host::new(&World::new());
        let before = tasks();
        h.undo(&with(LAPTOP)).await;
        pass(wait).await;
        if state == "starts" {
            h.after("waits").await;
        }
        assert_eq!(h.state(), state);
        h.stop.send(true).unwrap();
        pass(10.0).await;
        assert_eq!(h.command().is_some(), state == "starts", "{state}");
        assert_eq!((h.state().as_str(), tasks()), ("none", before), "{state}");
    }
}

// ---------- a start that failed ----------

/// Rows 15 and 20: nobody waits for an answer any more, so each owner page reads it, for 1 h. Without an answer
/// the service does not say that nothing started: the run loop still has the switch.
#[tokio::test(start_paused = true)]
async fn a_failed_start_stays_visible() {
    let ends = [
        ("an error", "failed", Some("cannot start the session: no space")),
        ("the run loop ended", "failed", Some("the monitor is stopping")),
        ("no answer in 60 s", "unknown", None),
    ];
    for (case, state, error) in ends {
        let mut h = Host::new(&World::new());
        let id = h.undo(&with(LAPTOP)).await;
        if case == "the run loop ended" {
            h.commands.close();
        }
        pass(5.0).await;
        h.after("waits").await;
        if case == "an error" {
            assert_eq!(h.answer(Err("cannot start the session: no space".into())).await, "failed");
        }
        pass(61.0).await;
        for who in [with(LAPTOP), AUTH.into(), NO_KEY.into()] {
            let v = h.seen(&who).await.unwrap()["switch"].clone();
            assert_eq!((&v["id"], &v["state"]), (&id.into(), &state.into()), "{case}");
            assert_eq!(v["error"].as_str(), error, "{case}: {v}");
        }
        assert_eq!(h.command().is_some(), state == "unknown", "{case}: the run loop has the switch");
        assert_eq!(h.cancel(AUTH, id).await.0, 409, "{case}");
        pass(3500.0).await;
        assert_eq!(h.state(), state, "{case}: before 1 h");
        pass(100.0).await;
        assert_eq!(h.state(), "none", "{case}: after 1 h");
    }
    // The next switch ends it, also one without an undo.
    let mut h = Host::new(&World::new());
    h.undo(AUTH).await;
    pass(5.0).await;
    h.after("waits").await;
    assert_eq!(h.answer(Err("no space".into())).await, "failed");
    pass(10.0).await;
    assert!(h.st.switches.take().is_ok());
    assert_eq!(h.state(), "none");
}

// ---------- who learns what ----------

/// Row 19 and the last paragraph of the table: the answers of a guest and of nobody are the same at home and away,
/// with and without a switch that waits. Only the live stream of an owner tells of a change.
#[tokio::test(start_paused = true)]
async fn only_an_owner_learns_of_home_and_of_the_switch() {
    let mut away = keys_only();
    away.wifi_elsewhere();
    away.eth().gateway_mac = Some(OTHER_ROUTER.into());
    let mut answers = Vec::new();
    for (w, code) in [(keys_only(), 202), (away, 409)] {
        let mut h = Host::new(&w);
        h.st.open_view = true;
        for switch in [false, true] {
            if switch {
                assert_eq!(h.post(&with(LAPTOP), UNDO).await.0, code);
            }
            for who in [with(VIEW), NO_KEY.into()] {
                let (code, v) = h.ask(&who, ("GET", "/api/control"), "").await;
                assert_eq!((code, v.get("undo")), (200, None), "{who}");
                answers.push((who.clone(), v));
                let refused = if who == NO_KEY { 401 } else { 403 };
                assert_eq!(h.post(&who, UNDO).await.0, refused, "{who}");
                assert_eq!(h.cancel(&who, 1).await.0, refused, "{who}");
            }
        }
    }
    for who in [with(VIEW), NO_KEY.into()] {
        let of_one: Vec<_> = answers.iter().filter(|(w, _)| *w == who).map(|(_, v)| v).collect();
        assert!(of_one.len() == 4 && of_one.iter().all(|v| *v == of_one[0]), "{who}: {of_one:?}");
    }
    // A server without a token gives everyone the role of the owner; control is off there.
    let h = Host::new(&World::new());
    let st = AppState { tokens: Arc::new(token::Tokens::new(None, None)), ..h.st.clone() };
    assert!(json(&ask(&st, DEVICE, ("GET", "/api/control"), &[], "").await.body).get("undo").is_none());
}

#[tokio::test(start_paused = true)]
async fn only_the_live_stream_of_an_owner_tells_of_a_switch() {
    let mut h = Host::new(&keys_only());
    h.st.open_view = true;
    let open = async |who: &str| {
        let r = router(h.st.clone()).call(Try::get("/api/live").add(who).request()).await.unwrap();
        assert_eq!(r.status(), 200, "{who}");
        r.into_body().into_data_stream()
    };
    let mut streams = Vec::new();
    for who in [with(LAPTOP), AUTH.into(), with(VIEW), NO_KEY.to_string()] {
        streams.push((who.clone(), open(&who).await));
    }
    let id = h.undo(&with(LAPTOP)).await;
    for told in ["it waits", "the cancel"] {
        for (who, s) in &mut streams {
            let got = tokio::time::timeout(secs(1.0), s.next()).await.ok().flatten().map(|b| b.unwrap());
            let owner = *who == with(LAPTOP) || who == AUTH;
            assert_eq!(got.as_deref(), owner.then_some(&b"event: control\ndata: {}\n\n"[..]), "{who}: {told}");
        }
        assert_eq!(h.cancel(AUTH, id).await.0, 200);
    }
}
