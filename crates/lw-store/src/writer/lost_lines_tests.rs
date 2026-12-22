//! Task 0598 (arch review B f10): a failed file counts only the lines that are not on the disk.

use super::*;
use crate::model::{Envelope, EventKind, Record, SCHEMA_VERSION, Stream};
use crate::recover::repair_tail;
use crate::writer::log_tests::writer;
use std::fs::{self, File};
use std::io;

/// A disk that is full after `room` bytes.
struct FullAfter {
    file: File,
    room: usize,
}

impl Write for FullAfter {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = b.len().min(self.room);
        if n == 0 {
            return Err(io::ErrorKind::StorageFull.into());
        }
        self.room -= n;
        self.file.write(&b[..n])
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// For a disk that gets full at each byte, also inside a line and between a line and its newline:
/// the lines in the repaired file and the lost lines are together all lines.
#[test]
fn lines_on_the_disk_and_lost_lines_are_all_lines_for_each_point_of_the_failure() {
    let lines: Vec<String> = (1..=4).map(|seq| format!("{{\"v\":1,\"seq\":{seq}}}\n")).collect();
    let bytes: usize = lines.iter().map(String::len).sum();
    let d = tempfile::tempdir().unwrap();
    for room in 0..bytes {
        let path = d.path().join(format!("{room}.jsonl"));
        let mut w = BufWriter::with_capacity(4096, FullAfter { file: File::create(&path).unwrap(), room });
        for l in &lines {
            w.write_all(l.as_bytes()).unwrap();
        }
        w.flush().unwrap_err();
        let lost = unwritten_lines(w);
        repair_tail(&path).unwrap();
        let kept = fs::read_to_string(&path).unwrap();
        assert!(lines.concat().starts_with(&kept), "{room}: {kept:?}");
        assert_eq!(kept.lines().count() as u64 + lost, 4, "full after {room} bytes: {lost} lost, the file has {kept:?}");
    }
}

/// A batch larger than the write buffer is partly on the disk before the flush fails. The writer
/// counts only the rest, and the next lines go to the repaired file.
#[test]
fn a_failed_flush_does_not_count_the_lines_that_the_buffer_already_wrote() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut w = writer(d.path(), &rt);
    let env = |seq: u64| Envelope {
        v: SCHEMA_VERSION,
        run: "r".into(),
        seq,
        ts: chrono::Utc::now(),
        mono_ns: 0,
        rec: Record::Event(EventKind::Note { text: "x".repeat(1000) }),
    };
    for seq in 0..100 {
        w.append(Stream::Events, &env(seq)).unwrap(); // about 110 KB; the buffer holds 64 KiB
    }
    let f = w.files.get_mut(&Stream::Events).unwrap();
    let path = f.path.clone();
    *f.w.get_mut() = File::open(&path).unwrap(); // read-only: each write fails from now on
    w.flush_all();

    let on_disk = crate::read::iter(path.parent().unwrap(), Stream::Events).count() as u64;
    assert!((1..100).contains(&on_disk), "the case needs lines on the disk and lines in the buffer: {on_disk}");
    assert_eq!(w.io_lost, 100 - on_disk, "{on_disk} of 100 lines are on the disk");
}
