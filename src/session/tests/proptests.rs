//! Property test of the session reader (task G7): a line of any bytes never stops the load. The
//! reader drops what it cannot parse and counts it.

use super::*;
use proptest::prelude::*;

/// Each case writes a small session to a temporary folder.
fn config() -> ProptestConfig {
    ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() }
}

proptest! {
    #![proptest_config(config())]

    /// Arbitrary bytes (also invalid UTF-8, NUL, CR, long runs, newlines that split them into
    /// several lines) between two good lines: the load succeeds and both good lines are read.
    #[test]
    fn arbitrary_bytes_in_a_line_never_stop_the_load(junk in prop::collection::vec(any::<u8>(), 0..400)) {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("meta.json"), META).unwrap();
        let mut data = (suspend(1) + "\n").into_bytes();
        data.extend_from_slice(&junk);
        data.push(b'\n');
        data.extend_from_slice((suspend(3) + "\n").as_bytes());
        std::fs::write(d.path().join("events-20260115.jsonl"), data).unwrap();
        let r = load(d.path(), &LoadOpts::default()).expect("a bad line is dropped, not an error");
        let ends = gap_ends(&r);
        prop_assert!(ends.contains(&"10:00:01".to_string()) && ends.contains(&"10:00:03".to_string()), "{ends:?}");
    }
}
