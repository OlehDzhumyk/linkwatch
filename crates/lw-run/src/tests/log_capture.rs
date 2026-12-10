//! The log capture of the lib tests of this crate: one helper, with the tracing witnesses.

use std::sync::OnceLock;

/// Captures what the current thread logs to `subscriber` while the guard lives.
///
/// Task 0466: tracing stores, for each log line, whether a subscriber wants it, at the first call
/// of the line. With one subscriber in the process (tracing-core 0.1.36 `JustOne`), it asks only
/// the subscriber of the thread of that first call. A capture that is the only subscriber then
/// loses each line that a thread without a capture called first. The witnesses live for the whole
/// process: with them, a capture is never the only subscriber, so tracing asks all of them.
///
/// Task 0469: there are two witnesses. A new subscriber sets `JustOne` when the process has at
/// most one subscriber after it. With one witness, the flag stays on until the first capture
/// registers, and a thread that read it before then could cache "no" after the capture's rebuild.
/// With two, the flag is already off when the first capture starts. A thread that read the flag before the second witness could still store
/// its result late; the capture's own start rebuilds every stored result.
pub(super) fn capture(subscriber: impl tracing::Subscriber + Send + Sync + 'static) -> tracing::subscriber::DefaultGuard {
    static WITNESSES: OnceLock<[tracing::Dispatch; 2]> = OnceLock::new();
    WITNESSES.get_or_init(|| std::array::from_fn(|_| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default())));
    tracing::subscriber::set_default(subscriber)
}
