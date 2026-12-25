//! Task 0843 (review 0840 r2 f1, f2, f6): the names of places in the texts of a finished report, the ids
//! of a guest over the changes of the sessions, and the thread of the live copies.

use super::guest_fields::{meta_of, run, state_of};
use super::guest_routes::{body, call, fixture, write_meta};
use crate::model::{Envelope, EventKind, HostAlertKind, Record, Stream};
use crate::{AppState, Role};
use std::path::Path;

const POINT: &str = "Qshelf nook";
const SESSION: &str = "20260301T130000Z_Qshelf_nook";

/// A state with the session [`SESSION`] at [`POINT`], and this event 130 s after its start: in its outage.
async fn state_with(data: &Path, event: EventKind) -> AppState {
    let m = meta_of(SESSION, POINT, "Qlabel");
    let at = m.started + chrono::TimeDelta::seconds(130);
    let state = state_of(data, vec![m], None, None).await;
    let line = Envelope { v: 1, run: "r".into(), seq: 9000, ts: at, mono_ns: 0, rec: Record::Event(event) };
    let file = data.join(SESSION).join(crate::store::stream_file_name(Stream::Events, at.date_naive()));
    let mut file = std::fs::OpenOptions::new().append(true).open(file).unwrap();
    std::io::Write::write_all(&mut file, (serde_json::to_string(&line).unwrap() + "\n").as_bytes()).unwrap();
    state
}

fn host_alert() -> EventKind {
    EventKind::host_alert(HostAlertKind::DriverReset, format!("reset, moved to {POINT}"), None)
}

/// The lines of `target` with `mark` for the owner and for a guest: the owner reads the name, a guest the
/// neutral one in the same place.
async fn owner_and_guest_read(state: &AppState, target: &str, mark: &str) {
    for (role, id, want, never) in [(Role::Owner, SESSION, POINT, "place-1"), (Role::View, "20260301T130000Z", "place-1", "Qshelf")] {
        let (code, text) = call(state, role, &target.replace("ID", id)).await;
        let lines: Vec<_> = text.lines().filter(|l| l.contains(mark)).collect();
        assert!(code == 200 && !lines.is_empty(), "{role:?}: {code}, no line with {mark:?}: {text}");
        assert!(lines.iter().all(|l| l.contains(&format!("moved to {want}")) && !l.contains(never)), "{role:?}: {lines:?}");
        assert!(role.owner() || !text.contains(never), "{role:?}: {text}");
    }
}

/// f1: the context of an episode, in the outage table of the export.
#[tokio::test]
async fn the_context_of_an_outage_names_no_place_to_a_guest() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_with(dir.path(), host_alert()).await;
    owner_and_guest_read(&state, "/api/report/export?session=ID&format=md", "host alert (driver_reset)").await;
}

/// f1: the arguments of a message. The Ukrainian pack makes its text from them, not from the English text.
#[tokio::test]
async fn the_arguments_of_a_message_name_no_place_to_a_guest() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_with(dir.path(), host_alert()).await;
    owner_and_guest_read(&state, "/api/support-report?sessions=ID&format=md&lang=uk&redact=none", "moved to").await;
}

/// f1: the other texts of the Markdown export, here a restarted task in the list of the gaps.
#[tokio::test]
async fn the_markdown_export_names_no_place_to_a_guest() {
    let dir = tempfile::tempdir().unwrap();
    let restart = EventKind::TaskRestart { task: "store".into(), error: format!("moved to {POINT}") };
    let state = state_with(dir.path(), restart).await;
    owner_and_guest_read(&state, "/api/report/export?session=ID&format=md", "store restarted: moved").await;
}

/// f2: the names are built again for each change of the sessions, and the ids of before keep their
/// meaning: a bare stamp opens no other session, and an id with a suffix opens its own.
#[tokio::test]
async fn the_ids_of_a_guest_keep_their_meaning_when_the_names_are_built_again() {
    let dir = tempfile::tempdir().unwrap();
    let (one, two) = ("20260301T120000Z_Qone", "20260301T120000Z_Qtwo");
    let running = |hour: u32| meta_of(&format!("20260301T{hour}0000Z_Qrun"), "Qrun", "Qlabel");
    let state = state_of(dir.path(), vec![meta_of(one, "Qone", "Qlabel")], Some(running(14)), None).await;
    let open = async |id: &str| {
        let (code, rep) = body(&state, Role::View, &format!("/api/report?session={id}")).await;
        (code, rep["session"].as_str().map(str::to_string))
    };
    let bare = "20260301T120000Z";
    assert_eq!(open(bare).await, (200, Some(bare.into())), "one session has the stamp");

    let (data, second) = (dir.path().to_path_buf(), meta_of(two, "Qtwo", "Qlabel"));
    tokio::task::spawn_blocking(move || write_meta(&data, &second)).await.unwrap();
    run(&state, running(15));
    let names = state.guest_names.get(&state).await;
    let (id_one, id_two) = (names.session_id(one), names.session_id(two));
    assert!(id_one != id_two && id_two.len() == 33, "{id_one} {id_two}");

    std::fs::remove_dir_all(dir.path().join(one)).unwrap();
    run(&state, running(16));
    assert_eq!(open(bare).await.0, 404, "the old id of the deleted session opens another one");
    assert_eq!(open(&id_one).await.0, 404);
    assert_eq!(open(&id_two).await, (200, Some(id_two.clone())), "the id of the session that stays");
}

/// f6: the copy of the live state for a guest is made on a blocking thread. The one blocking thread is
/// busy here, so an answer that is ready was made on the async thread. The owner has no copy: its answer
/// is ready, which proves that nothing else waits.
#[test]
fn the_live_copies_for_a_guest_are_made_off_the_async_thread() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().max_blocking_threads(1).build().unwrap();
    rt.block_on(async {
        let f = fixture().await;
        for target in ["/api/status", "/api/events", "/api/speed", "/api/scan"] {
            // The names are there: a guest request does not wait for them.
            f.state.guest_names.get(&f.state).await;
            let (free, busy) = std::sync::mpsc::channel::<()>();
            let blocker = tokio::task::spawn_blocking(move || busy.recv());
            let owner = std::pin::pin!(call(&f.state, Role::Owner, target));
            assert!(matches!(futures::poll!(owner), std::task::Poll::Ready((200, _))), "{target}: the owner waits");
            let mut guest = std::pin::pin!(call(&f.state, Role::View, target));
            assert!(futures::poll!(guest.as_mut()).is_pending(), "{target}: the copy is made on the async thread");
            free.send(()).unwrap();
            assert_eq!(guest.await.0, 200, "{target}");
            blocker.await.unwrap().unwrap();
        }
    });
}
