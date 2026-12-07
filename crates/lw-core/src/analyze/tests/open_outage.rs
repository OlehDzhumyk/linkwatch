//! Task 0336 (Gemini round 2 f6): `Report::outage_start` names only an outage that is still open
//! at the end of the data. A path without link adds no tick to its episode and closes none, so
//! an episode stays unclosed while the other path moves the end of the report on.
use super::*;

/// The Ethernet path fails from 100 s for 30 s, then its cable is out (no link) until the end;
/// the Wi-Fi path is fine. The data ends `unplugged_s` seconds after the last bad tick.
fn outage_start_after_unplug(unplugged_s: i64) -> Option<DateTime<Utc>> {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    for i in 0..=129 + unplugged_s {
        let t = t0 + Duration::seconds(i);
        let eth = match i {
            100..130 => PathState::LanDown,
            130.. => PathState::LinkDown,
            _ => PathState::Ok,
        };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, PathState::Ok, 3.0)));
        a.push(&env(t, samp("eth0", IfaceRole::Ethernet, eth, 1.0)));
    }
    a.finish(&[]).outage_start
}

#[test]
fn an_unclosed_episode_older_than_the_merge_gap_names_no_open_outage() {
    let gap = Opts::default().merge_gap_s;
    let start = DateTime::from_timestamp(1_800_000_100, 0);
    assert_eq!(outage_start_after_unplug(gap), start, "inside the merge gap the outage is still open");
    for late in [gap + 1, gap + 600] {
        assert_eq!(outage_start_after_unplug(late), None, "{late} s after the last bad tick the outage is over");
    }
}
