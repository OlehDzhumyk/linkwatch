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

/// True when systemd connected stdout to the journal: `JOURNAL_STREAM` names the device and the
/// inode of stdout. A process that only inherited the variable (a shell run from a unit, a child
/// with another stdout) has another stdout, and gets the plain log (task 0546).
pub(crate) fn under_journald() -> bool {
    stream_is(std::env::var("JOURNAL_STREAM").ok().as_deref(), stdout_id())
}

/// The device and the inode of stdout, from `fstat` of its descriptor.
#[cfg(unix)]
fn stdout_id() -> Option<(u64, u64)> {
    use std::os::fd::AsFd;
    use std::os::unix::fs::MetadataExt;
    let fd = io::stdout().as_fd().try_clone_to_owned().ok()?;
    let meta = std::fs::File::from(fd).metadata().ok()?;
    Some((meta.dev(), meta.ino()))
}

/// No device and inode of stdout on another OS: there is no journald, so `under_journald` is false.
#[cfg(not(unix))]
fn stdout_id() -> Option<(u64, u64)> {
    None
}

/// True when `var` (`JOURNAL_STREAM`, `<device>:<inode>` in decimal, `sd-daemon(3)`) names `stdout`.
/// An unset or malformed variable, or another device or inode: false.
fn stream_is(var: Option<&str>, stdout: Option<(u64, u64)>) -> bool {
    let (Some(var), Some(stdout)) = (var, stdout) else { return false };
    let Some((dev, ino)) = var.split_once(':') else { return false };
    matches!((dev.parse::<u64>(), ino.parse::<u64>()), (Ok(d), Ok(i)) if (d, i) == stdout)
}

/// The logger of the process: under journald a priority prefix on each line and no colour or time
/// (journald adds both); else the plain CLI log. `out` is stdout; a test gives a buffer.
pub(crate) fn logger<M>(journal: bool, filter: tracing_subscriber::EnvFilter, out: M) -> Box<dyn tracing::Subscriber + Send + Sync>
where
    M: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let b = tracing_subscriber::fmt().with_env_filter(filter).with_target(false);
    if journal {
        Box::new(b.with_writer(Journal(out)).with_ansi(false).without_time().finish())
    } else {
        Box::new(b.with_writer(out).finish())
    }
}

/// Wraps a writer: each line of an event starts with the priority prefix of its level (journald
/// reads each newline as a new entry, and an entry without a prefix has priority `info`).
#[derive(Clone)]
pub(crate) struct Journal<M>(pub(crate) M);

pub(crate) struct Prefixed<W> {
    prefix: &'static str,
    /// The next byte starts a line: it needs the prefix first. No prefix after the last newline
    /// of an event, so the event does not end with an empty entry.
    line_start: bool,
    out: W,
}

impl<W: Write> Write for Prefixed<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        for line in buf.split_inclusive(|b| *b == b'\n') {
            if self.line_start {
                self.out.write_all(self.prefix.as_bytes())?;
            }
            self.out.write_all(line)?;
            self.line_start = line.ends_with(b"\n");
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

impl<'a, M: MakeWriter<'a>> MakeWriter<'a> for Journal<M> {
    type Writer = Prefixed<M::Writer>;
    fn make_writer(&'a self) -> Self::Writer {
        Prefixed { prefix: priority_prefix(&Level::INFO), line_start: true, out: self.0.make_writer() }
    }
    fn make_writer_for(&'a self, meta: &tracing::Metadata<'_>) -> Self::Writer {
        Prefixed { prefix: priority_prefix(meta.level()), line_start: true, out: self.0.make_writer_for(meta) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tracing_subscriber::EnvFilter;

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

    /// What the logger of the process writes for `log`, journald or not.
    fn written(journal: bool, log: impl FnOnce()) -> String {
        let buf = Buf::default();
        let dispatch = tracing::Dispatch::new(logger(journal, EnvFilter::new("info"), buf.clone()));
        tracing::dispatcher::with_default(&dispatch, log);
        let bytes = buf.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    /// `journalctl -p warning` needs the level prefix; journald shows escape codes as garbage and
    /// adds the time itself.
    #[test]
    fn each_level_gets_its_priority_and_no_line_has_colour_codes_or_a_time() {
        let text = written(true, || {
            tracing::error!("e");
            tracing::warn!("w");
            tracing::info!("i");
        });
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text:?}");
        assert!(lines[0].starts_with("<3>ERROR e") && lines[1].starts_with("<4> WARN w") && lines[2].starts_with("<6> INFO i"), "{text:?}");
        assert!(!text.contains('\x1b'), "{text:?}");
    }

    /// The CLI log (not under journald) has no prefix: as before this task.
    #[test]
    fn the_plain_log_has_no_priority_prefix() {
        let text = written(false, || tracing::error!("e"));
        assert!(!text.contains("<3>") && text.contains("ERROR") && text.ends_with("e\n"), "{text:?}");
    }

    /// An event text of 1, 2 and 3 lines (a panic of `assert_eq!` has many): every line has the
    /// prefix of the level, and the event ends without an empty entry.
    #[test]
    fn every_line_of_a_multi_line_text_has_its_priority() {
        for text in ["one", "one\ntwo", "one\ntwo\nthree"] {
            let out = written(true, || tracing::error!("{text}"));
            let lines: Vec<&str> = out.lines().collect();
            assert_eq!(lines.len(), text.lines().count(), "{out:?}");
            assert!(lines.iter().all(|l| l.starts_with("<3>")), "{out:?}");
            assert!(out.ends_with('\n') && !out.ends_with("\n\n"), "{out:?}");
        }
    }

    /// The variable must name this stdout: unset, malformed, same device with another inode,
    /// another device with the same inode, and no stdout to compare.
    #[test]
    fn the_variable_must_name_the_device_and_the_inode_of_stdout() {
        let out = Some((64, 9001));
        assert!(stream_is(Some("64:9001"), out));
        assert!(!stream_is(None, out));
        assert!(!stream_is(Some(""), out));
        assert!(!stream_is(Some("64"), out));
        assert!(!stream_is(Some("64:x"), out));
        assert!(!stream_is(Some("64:9001:1"), out));
        assert!(!stream_is(Some("64:9002"), out), "same device, other inode");
        assert!(!stream_is(Some("65:9001"), out), "other device, same inode");
        assert!(!stream_is(Some("64:9001"), None));
    }
}
