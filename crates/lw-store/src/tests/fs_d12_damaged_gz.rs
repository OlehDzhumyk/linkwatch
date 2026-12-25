//! fs_d12: a day with a plain file and a `.gz` that is damaged or does not have all lines
//! (task 0802). No start and no compression may lose a line that was readable.

use super::*;
use crate::recover::recover_session;
use flate2::Compression;
use flate2::write::GzEncoder;
use std::ops::Range;

const DAY_FILE: &str = "events-20260201.jsonl";

fn line(seq: u64) -> String {
    line_of("r", seq)
}

fn line_of(run: &str, seq: u64) -> String {
    let env = Envelope {
        v: 1,
        run: run.into(),
        seq,
        ts: t(2026, 2, 1, 10, 0, 0) + chrono::TimeDelta::seconds(seq as i64),
        mono_ns: seq,
        rec: note(&format!("n{seq}")),
    };
    serde_json::to_string(&env).unwrap() + "\n"
}

fn lines(seqs: Range<u64>) -> String {
    seqs.map(line).collect()
}

fn gzip(text: &str, level: Compression) -> Vec<u8> {
    let mut enc = GzEncoder::new(Vec::new(), level);
    enc.write_all(text.as_bytes()).unwrap();
    enc.finish().unwrap()
}

/// The seqs that a report reads, in its order, and the count of the unreadable lines and files.
fn read_day(dir: &Path) -> (Vec<u64>, u64) {
    let mut it = read::iter(dir, Stream::Events);
    let seqs = it.by_ref().map(|e| e.seq).collect();
    (seqs, it.skipped())
}

/// The trial of the audit: 3600 good lines in the plain file, a `.gz` that is cut in the middle.
#[tokio::test]
async fn fs_d12_a_start_with_a_cut_gz_keeps_every_line_of_the_plain_file() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    fs::create_dir(&dir).unwrap();
    let (plain, all) = (dir.join(DAY_FILE), lines(0..3600));
    let whole = gzip(&all, Compression::new(6));
    fs::write(&plain, &all).unwrap();
    fs::write(compress::gz_path(&plain), &whole[..whole.len() / 2]).unwrap();
    let want: Vec<u64> = (0..3600).collect();
    assert_eq!(read_day(&dir).0, want, "readable before the start");

    let (done, mut finished) = mpsc::unbounded_channel();
    let hk = Hooks { compress: reporting_compressor(done), ..hooks(TestClock::at(t(2026, 2, 2, 10, 0, 0))) };
    let (h, info) = open_with(d.path(), meta("s"), &Storage { compress_old: true, ..cfg() }, (), hk).await.unwrap();
    assert_eq!(info.next_seq, 3600);
    tokio::time::timeout(Duration::from_secs(20), finished.recv()).await.expect("no compression at the start");
    h.close(serde_json::json!({})).await.unwrap();

    let (seqs, skipped) = read_day(&dir);
    assert_eq!((seqs.len(), skipped), (3600, 0), "readable after the start");
    assert_eq!(seqs, want);
    assert!(!plain.exists(), "the day is stored two times");
}

/// The `.gz` of a day, as a fault or a stop left it.
#[derive(Debug, Clone, Copy)]
enum Gz {
    Absent,
    /// Whole, with these seqs.
    Lines(u64, u64),
    /// Whole, with 0..100 but not 40..50.
    Hole,
    /// 0..100, the second half of the file is not there.
    Cut,
    /// 0..100, the checksum does not match and nothing else is wrong.
    Checksum,
    /// 0..100, line 40 is another valid line and line 41 is no JSON.
    Changed,
    Empty,
    /// 0..100 and then bytes that are no gzip member.
    Tail,
}

impl Gz {
    fn bytes(self) -> Option<Vec<u8>> {
        let mut whole = gzip(&lines(0..100), Compression::new(6));
        let n = whole.len();
        Some(match self {
            Gz::Absent => return None,
            Gz::Lines(from, to) => gzip(&lines(from..to), Compression::new(6)),
            Gz::Hole => gzip(&(lines(0..40) + &lines(50..100)), Compression::new(6)),
            Gz::Cut => whole[..n / 2].to_vec(),
            Gz::Checksum => {
                whole[n - 8] ^= 1;
                whole
            }
            Gz::Changed => {
                // Not compressed, so a change of the text is a change of a line and of nothing else.
                let mut raw = gzip(&lines(0..100), Compression::none());
                for (old, new) in
                    [(r#""text":"n40""#, r#""text":"n4X""#), (r#"{"v":1,"run":"r","seq":41,"#, r#"XXv":1,"run":"r","seq":41,"#)]
                {
                    let i = raw.windows(old.len()).position(|w| w == old.as_bytes()).unwrap();
                    raw[i..i + new.len()].copy_from_slice(new.as_bytes());
                }
                raw
            }
            Gz::Empty => Vec::new(),
            Gz::Tail => [whole, b"no gzip".to_vec()].concat(),
        })
    }
}

/// The plain file of the day.
#[derive(Debug, Clone, Copy)]
enum Plain {
    Absent,
    Lines(u64, u64),
    /// These seqs, and then the first half of the next line.
    Cut(u64, u64),
    /// These seqs, written by another run: other lines than those of the `.gz` with the same seq.
    OtherRun(u64, u64),
}

/// A session folder with the two files.
fn day(gz: Gz, plain: Plain) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join(DAY_FILE);
    if let Some(bytes) = gz.bytes() {
        fs::write(compress::gz_path(&src), bytes).unwrap();
    }
    match plain {
        Plain::Absent => {}
        Plain::Lines(from, to) => fs::write(&src, lines(from..to)).unwrap(),
        Plain::OtherRun(from, to) => fs::write(&src, (from..to).map(|s| line_of("q", s)).collect::<String>()).unwrap(),
        Plain::Cut(from, to) => fs::write(&src, lines(from..to) + &line(to)[..30]).unwrap(),
    }
    d
}

/// What a start does with the days before today: the recovery, then each compression.
fn start(dir: &Path) {
    let found = recover_session(dir, chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()).unwrap();
    for src in found.old_files {
        compress::compress_file(&src).unwrap();
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    v.sort();
    v
}

/// Every state of the two files. After a start one whole `.gz` has each readable line one time, in
/// order. A damaged `.gz` alone is in the next test.
#[test]
fn fs_d12_a_start_puts_every_readable_line_of_both_files_in_one_gz() {
    use Gz::*;
    use Plain::{Cut as Torn, Lines as Good, OtherRun};
    let rows: [(Gz, Plain, Range<u64>); 28] = [
        (Absent, Good(0, 100), 0..100),
        (Absent, Torn(0, 100), 0..100),
        (Lines(0, 100), Plain::Absent, 0..100),
        (Lines(0, 100), Good(0, 100), 0..100),
        (Lines(0, 100), Torn(0, 100), 0..100),
        (Lines(0, 100), Good(0, 0), 0..100),
        (Lines(0, 60), Good(0, 100), 0..100),
        (Lines(0, 60), Torn(0, 100), 0..100),
        (Lines(0, 100), Good(100, 150), 0..150),
        (Lines(0, 100), Good(50, 150), 0..150),
        (Lines(50, 150), Good(0, 60), 0..150),
        (Lines(50, 150), Torn(0, 60), 0..150),
        (Hole, Good(0, 100), 0..100),
        (Hole, Good(30, 60), 0..100),
        (Hole, Torn(0, 100), 0..100),
        (Cut, Good(0, 100), 0..100),
        (Cut, Torn(0, 100), 0..100),
        (Cut, Good(5, 100), 0..100),
        (Checksum, Good(0, 100), 0..100),
        (Checksum, Good(100, 120), 0..120),
        (Checksum, Good(0, 20), 0..100),
        (Changed, Good(0, 100), 0..100),
        (Changed, Good(30, 60), 0..100),
        (Empty, Good(0, 100), 0..100),
        (Empty, Torn(0, 100), 0..100),
        (Tail, Good(90, 120), 0..120),
        (Lines(0, 100), OtherRun(90, 110), 0..110),
        (Checksum, OtherRun(90, 110), 0..110),
    ];
    for (gz, plain, want) in rows {
        let d = day(gz, plain);
        let before = read_day(d.path()).0;
        let mut once = before.clone();
        once.dedup();
        assert_eq!(once, before, "{gz:?} {plain:?}: a line is read two times before the start");
        start(d.path());
        let mut want: Vec<u64> = want.collect();
        if let OtherRun(from, _) = plain {
            want.extend(from..100); // both runs have a line with these seqs
            want.sort_unstable();
        }
        assert_eq!(read_day(d.path()), (want.clone(), 0), "{gz:?} {plain:?}");
        assert!(before.iter().all(|s| want.contains(s)), "{gz:?} {plain:?}: a line was readable only before the start");
        assert_eq!(names(d.path()), [format!("{DAY_FILE}.gz")], "{gz:?} {plain:?}");
        let texts: Vec<Record> = read::iter(d.path(), Stream::Events).map(|e| e.rec).collect();
        assert!(texts == want.iter().map(|s| note(&format!("n{s}"))).collect::<Vec<_>>(), "{gz:?} {plain:?}: a changed line stays");
    }
}

/// A damaged `.gz` without a plain file: nothing can repair it, so it stays as it is (D9).
#[test]
fn fs_d12_a_damaged_gz_without_a_plain_file_is_not_touched() {
    for gz in [Gz::Cut, Gz::Checksum, Gz::Changed, Gz::Empty, Gz::Tail] {
        for plain in [Plain::Absent, Plain::Lines(0, 0)] {
            let d = day(gz, plain);
            start(d.path());
            let now = fs::read(compress::gz_path(&d.path().join(DAY_FILE))).unwrap();
            assert!(Some(now) == gz.bytes(), "{gz:?} {plain:?}");
            assert_eq!(names(d.path()).len(), 1, "{gz:?} {plain:?}: an empty plain file stays");
        }
    }
}

/// A stop or a power loss at each step of the exchange: a reader finds each line one time before the
/// next start, and that start ends the exchange. A temporary file of an old run is there too.
#[test]
fn fs_d12_a_stop_at_each_step_of_the_exchange_loses_no_line() {
    use compress::Stage::{ReadBack, Renamed};
    let rows = [
        (Gz::Absent, Plain::Lines(0, 100)),
        (Gz::Cut, Plain::Lines(5, 100)),
        (Gz::Checksum, Plain::Lines(100, 120)),
        (Gz::Lines(0, 100), Plain::Lines(100, 120)),
        (Gz::Lines(0, 100), Plain::Lines(0, 100)),
    ];
    for (gz, plain) in rows {
        let d = day(gz, plain);
        fs::write(d.path().join(format!("{DAY_FILE}.gz.tmp")), "an old run").unwrap();
        let want = read_day(d.path()).0;
        let stops = Mutex::new(Vec::new());
        compress::compress_observed(&d.path().join(DAY_FILE), &|at| {
            let copy = tempfile::tempdir().unwrap();
            for name in names(d.path()) {
                fs::copy(d.path().join(&name), copy.path().join(&name)).unwrap();
            }
            stops.lock().unwrap().push((at, copy));
        })
        .unwrap();
        let stops = stops.into_inner().unwrap();
        let reached: Vec<_> = stops.iter().map(|(at, _)| *at).collect();
        assert!(reached.ends_with(&[ReadBack, Renamed]) || reached == [Renamed], "{reached:?}");
        for (at, copy) in stops {
            assert_eq!(read_day(copy.path()).0, want, "{gz:?} {plain:?}: read after a stop at {at:?}");
            start(copy.path());
            assert_eq!(read_day(copy.path()), (want.clone(), 0), "{gz:?} {plain:?}: after the next start, stop at {at:?}");
            assert_eq!(names(copy.path()), [format!("{DAY_FILE}.gz")], "{gz:?} {plain:?}: stop at {at:?}");
        }
    }
}

/// Runs a compression that must fail and leave both files as they were.
fn assert_fails_and_changes_nothing(d: &Path, at: &dyn Fn(compress::Stage)) {
    let src = d.join(DAY_FILE);
    let both = || (fs::read(&src).unwrap(), fs::read(compress::gz_path(&src)).unwrap());
    let before = both();
    assert!(compress::compress_observed(&src, at).is_err(), "the compression worked");
    assert!(both() == before, "a file of the day changed");
}

/// The disk stores the new file wrong: it is read back before it takes the place of the old one.
#[test]
fn fs_d12_a_new_gz_that_does_not_read_back_replaces_nothing() {
    for plain in [Plain::Lines(0, 100), Plain::Lines(100, 120)] {
        let d = day(Gz::Lines(0, 50), plain);
        let tmp = d.path().join(format!("{DAY_FILE}.gz.tmp"));
        // Cut, and whole with other lines.
        for bad in [&gzip(&lines(0..100), Compression::new(6))[..100], &gzip(&lines(0..99), Compression::new(6))] {
            assert_fails_and_changes_nothing(d.path(), &|at| {
                if at == compress::Stage::Written {
                    fs::write(&tmp, bad).unwrap();
                }
            });
            assert!(!tmp.exists(), "the bad file stays");
        }
    }
}

/// No space for the new file: `/dev/full` answers each write with that error.
#[cfg(target_os = "linux")]
#[test]
fn fs_d12_no_space_for_the_new_gz_changes_nothing() {
    for gz in [Gz::Cut, Gz::Lines(0, 50)] {
        let d = day(gz, Plain::Lines(0, 100));
        std::os::unix::fs::symlink("/dev/full", d.path().join(format!("{DAY_FILE}.gz.tmp"))).unwrap();
        assert_fails_and_changes_nothing(d.path(), &|_| {});
        assert_eq!(read_day(d.path()).0, (0..100).collect::<Vec<_>>());
    }
}

/// A folder where no file can be made or removed.
#[cfg(unix)]
#[test]
fn fs_d12_a_read_only_folder_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    for gz in [Gz::Cut, Gz::Lines(0, 50), Gz::Lines(0, 100)] {
        let d = day(gz, Plain::Lines(0, 100));
        let mode = |m| fs::set_permissions(d.path(), fs::Permissions::from_mode(m)).unwrap();
        mode(0o555);
        let root = File::create(d.path().join("probe")).is_ok(); // root writes there all the same
        if !root {
            assert_fails_and_changes_nothing(d.path(), &|_| {});
            assert_eq!(read_day(d.path()).0, (0..100).collect::<Vec<_>>());
        }
        mode(0o755);
    }
}

/// An error of the OS is not damage: the `.gz` may be readable at the next start. A folder with that
/// name opens and gives an error at the read.
#[cfg(unix)]
#[test]
fn fs_d12_a_gz_that_the_os_cannot_read_is_not_replaced() {
    let d = day(Gz::Absent, Plain::Lines(0, 100));
    let src = d.path().join(DAY_FILE);
    fs::create_dir(compress::gz_path(&src)).unwrap();
    let e = compress::compress_observed(&src, &|at| panic!("a new file was started: {at:?}")).unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::IsADirectory);
    assert_eq!(names(d.path()), [DAY_FILE.to_string(), format!("{DAY_FILE}.gz")]);
}

/// A compression that outlived its store is between the rename and the delete. It deletes the plain
/// file by its name, so a start must not make room there for a new file of the writer.
#[test]
fn fs_d12_a_start_leaves_a_copy_that_a_compression_still_holds() {
    let d = day(Gz::Lines(0, 100), Plain::Lines(0, 100));
    let src = d.path().join(DAY_FILE);
    let held = crate::claim::claim(&src).unwrap();
    assert!(held.is_some());
    recover_session(d.path(), chrono::NaiveDate::from_ymd_opt(2026, 2, 1).unwrap()).unwrap();
    assert!(src.exists(), "removed under a running compression");
}

/// The journal says what a damaged `.gz` cost, and names the day file only by its stamp.
#[test]
fn fs_d12_the_journal_says_what_was_dropped_of_a_damaged_gz() {
    use crate::session_id::log_tests::{SESSION, STAMP, assert_named};
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join(SESSION);
    fs::rename(day(Gz::Changed, Plain::Lines(50, 120)).keep(), &dir).unwrap();
    let gz = compress::gz_path(&dir.join(DAY_FILE));
    let (log, _g) = crate::session_id::capture::capture();
    start(&dir);
    assert_named(&log, d.path(), "damaged .gz of a day replaced", &format!("{STAMP}/{DAY_FILE}.gz"), &gz);
    let shown = log.visible().join("\n");
    assert!(shown.contains("lines_only_there=49") && shown.contains("unreadable_lines=1"), "{shown}");
}

/// Review 0802 r1 f1: a line longer than a reader takes is dropped when two files are joined. The
/// journal says it in its own words, and calls a `.gz` damaged only when it is.
#[test]
fn fs_d12_a_dropped_long_line_is_not_called_a_damaged_gz() {
    use crate::session_id::log_tests::SESSION;
    let with_long = |a: Range<u64>, b: Range<u64>| lines(a) + &"x".repeat(read::MAX_LINE + 5) + "\n" + &lines(b);
    let whole = |text: &str| gzip(text, Compression::fast());
    let damaged = |text: &str| [whole(text), b"no gzip".to_vec()].concat();
    // The .gz, the plain file; the long lines dropped of the plain file and of a whole .gz; the lines
    // dropped of a damaged .gz.
    let rows = [
        (whole(&lines(0..100)), with_long(100..110, 110..120), Some((1, 0)), None),
        (damaged(&lines(0..100)), with_long(100..110, 110..120), Some((1, 0)), Some(0)),
        (whole(&with_long(0..50, 50..100)), lines(100..120), Some((0, 1)), None),
        (damaged(&with_long(0..50, 50..100)), lines(100..120), None, Some(1)),
    ];
    for (n, (gz, plain, long, unreadable)) in rows.into_iter().enumerate() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join(SESSION);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(DAY_FILE), plain).unwrap();
        fs::write(compress::gz_path(&dir.join(DAY_FILE)), gz).unwrap();
        let (log, _g) = crate::session_id::capture::capture();
        start(&dir);
        assert_eq!(read_day(&dir), ((0..120).collect(), 0), "row {n}");
        let shown: Vec<String> = log.visible();
        let one = |text: &str| shown.iter().filter(|l| l.contains(text)).cloned().collect::<Vec<_>>();
        let (of_damage, of_long) = (one("damaged .gz"), one("too long for each reader"));
        assert_eq!((of_damage.len(), of_long.len()), (unreadable.iter().len(), long.iter().len()), "row {n}: {shown:?}");
        if let Some(count) = unreadable {
            assert!(of_damage[0].contains(&format!("unreadable_lines={count}")), "row {n}: {of_damage:?}");
        }
        if let Some((plain, gz)) = long {
            assert!(of_long[0].contains(&format!("in_plain_file={plain} in_old_gz={gz}")), "row {n}: {of_long:?}");
        }
    }
}
