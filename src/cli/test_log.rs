//! The log capture of the tests of this binary: one helper for the start check and the wire tests.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::Notify;

/// The log lines of this thread. Each write wakes `holds`.
#[derive(Clone, Default)]
pub(crate) struct Log(Arc<Mutex<Vec<u8>>>, Arc<Notify>);

impl std::io::Write for Log {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        self.1.notify_one();
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Log {
    /// Captures what the current thread logs while the guard lives.
    ///
    /// Task 0466: tracing stores, for each log line, whether a subscriber wants it, at the first
    /// call of the line. With one subscriber in the process (tracing-core 0.1.36 `JustOne`), it
    /// asks only the subscriber of the thread of that first call. A capture that is the only
    /// subscriber then loses each line that a thread without a capture called first. The witnesses
    /// live for the whole process: with them, a capture is never the only subscriber, so tracing
    /// asks all of them.
    ///
    /// Task 0469: there are two witnesses. A new subscriber sets `JustOne` when the process has
    /// at most one subscriber after it. With one witness, the flag stays on until the first
    /// capture registers, and a thread that read it before then could cache "no" after the
    /// capture's rebuild. With two, the flag is already off when the first capture starts. A thread that read the flag before the second witness
    /// could still store its result late; the capture's own start rebuilds every stored result.
    pub(crate) fn capture(&self) -> tracing::subscriber::DefaultGuard {
        static WITNESSES: OnceLock<[tracing::Dispatch; 2]> = OnceLock::new();
        WITNESSES.get_or_init(|| std::array::from_fn(|_| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default())));
        let log = self.clone();
        tracing::subscriber::set_default(tracing_subscriber::fmt().with_ansi(false).with_writer(move || log.clone()).finish())
    }

    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }

    pub(crate) fn lines_with(&self, part: &str) -> Vec<String> {
        self.text().lines().filter(|l| l.contains(part)).map(str::to_string).collect()
    }

    /// Waits until the log holds `want`, woken by each write (no sleep, no sample count). False after `limit`.
    pub(crate) async fn holds(&self, want: &str, limit: Duration) -> bool {
        let found = async {
            while !self.text().contains(want) {
                self.1.notified().await
            }
        };
        tokio::time::timeout(limit, found).await.is_ok()
    }
}
