//! The log writer for journald (task 0542): a level prefix and no colour codes.
//!
//! Under systemd, stdout goes to the journal. Without a `<N>` prefix every line has priority
//! `info`, so `journalctl -p warning` shows nothing. ANSI codes make the text unreadable there.

use std::io::{self, Write};
use tracing::Level;
use tracing_subscriber::fmt::MakeWriter;

/// The syslog prefix of `level` (`sd-daemon(3)`: `<3>` error, `<4>` warning, `<6>` info, `<7>` debug).
pub(crate) fn priority_prefix(level: &Level) -> &'static str {
    match *level {
        Level::ERROR => "<3>",
        Level::WARN => "<4>",
        Level::INFO => "<6>",
        Level::DEBUG | Level::TRACE => "<7>",
    }
}

/// True when systemd connected stdout to the journal (`JOURNAL_STREAM` is set).
pub(crate) fn under_journald() -> bool {
    std::env::var_os("JOURNAL_STREAM").is_some()
}

/// Wraps a writer: each event starts with the priority prefix of its level.
#[derive(Clone)]
pub(crate) struct Journal<M>(pub(crate) M);

pub(crate) struct Prefixed<W> {
    prefix: Option<&'static str>,
    out: W,
}

impl<W: Write> Write for Prefixed<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(p) = self.prefix.take() {
            self.out.write_all(p.as_bytes())?;
        }
        self.out.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

impl<'a, M: MakeWriter<'a>> MakeWriter<'a> for Journal<M> {
    type Writer = Prefixed<M::Writer>;
    fn make_writer(&'a self) -> Self::Writer {
        Prefixed { prefix: Some(priority_prefix(&Level::INFO)), out: self.0.make_writer() }
    }
    fn make_writer_for(&'a self, meta: &tracing::Metadata<'_>) -> Self::Writer {
        Prefixed { prefix: Some(priority_prefix(meta.level())), out: self.0.make_writer_for(meta) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Buf(Arc<Mutex<Vec<u8>>>);
    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    impl<'a> MakeWriter<'a> for Buf {
        type Writer = Buf;
        fn make_writer(&'a self) -> Buf {
            self.clone()
        }
    }

    /// `journalctl -p warning` needs the level prefix; journald shows escape codes as garbage.
    #[test]
    fn each_level_gets_its_priority_and_no_line_has_colour_codes() {
        let buf = Buf::default();
        let sub = tracing_subscriber::fmt().with_writer(Journal(buf.clone())).with_ansi(false).without_time().with_target(false).finish();
        tracing::subscriber::with_default(sub, || {
            tracing::error!("e");
            tracing::warn!("w");
            tracing::info!("i");
        });
        let text = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text:?}");
        assert!(lines[0].starts_with("<3>") && lines[1].starts_with("<4>") && lines[2].starts_with("<6>"), "{text:?}");
        assert!(!text.contains('\x1b'), "{text:?}");
    }
}
