//! Task 0616: the mark desk is one static of the process (`mark_intake::desk`), and each session
//! opens it. Under `cargo test` the tests are threads of one process, so a mark of one test could go
//! to the session of another. A test that runs a session holds this lock from its first line.

use crate::mark_intake::{desk, web_request};
use crate::model::MarkSource;
use std::sync::Arc;
use tokio::sync::{Mutex, MutexGuard};

/// A tokio mutex: a test holds it across `.await`, and a test that panics does not poison it.
static ALONE: Mutex<()> = Mutex::const_new(());

/// Waits until no other test runs a session. The desk is then closed and has no recent mark.
pub(crate) async fn own_desk() -> MutexGuard<'static, ()> {
    let alone = ALONE.lock().await;
    // The desk keeps the time of its last mark for the gap rule (10 s). A mark of 1970 takes the
    // place of the one of the test before. "Too soon" says that such a mark is there already.
    desk().open(Arc::new(|_| true));
    let _ = desk().accept(&web_request(None, 0, chrono::DateTime::UNIX_EPOCH), MarkSource::Web, chrono::Utc::now());
    desk().close();
    alone
}
