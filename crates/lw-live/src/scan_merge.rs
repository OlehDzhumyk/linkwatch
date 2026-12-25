//! The neighbour list of the live view: every network of the last few scans, not of one scan
//! (task 0515). One scan misses weak and 5 GHz networks, so a short list reads as "linkwatch sees
//! less". The scan frequency does not change; the live state only keeps the scans it gets.

use crate::model::{ScanBss, ScanReport, mac_octets};
use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use std::collections::VecDeque;
use std::time::Duration;

pub mod limits {
    /// Scans that make the list. The standard profile scans each 900 s, so 4 scans cover 1 hour:
    /// a network that one scan misses is in the next one or the one after.
    pub const SCANS_MERGED: usize = 4;
    /// A network not seen for this long is gone from the list, also when fewer than
    /// [`SCANS_MERGED`] scans exist (a scan task that stopped must not keep a ghost list).
    pub const SCAN_AGE_LIMIT_S: i64 = 3600;
}

/// What the list says about one network of a [`MergedScan`], in the order of its `report.bss`.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Sighting {
    /// Seconds since the scan that saw the network last.
    pub age_s: u32,
    /// The last scan has the network. `false`: the list must not claim that it is there now.
    pub in_last: bool,
}

/// The merged neighbour list of one interface: the newest values of each network.
#[derive(Debug, Clone, PartialEq)]
pub struct MergedScan {
    /// The networks of the last scans (the networks of the last scan first); `fresh` and
    /// `reason` are those of the last scan.
    pub report: ScanReport,
    /// One entry for each network of `report.bss`, in the same order.
    pub sightings: Vec<Sighting>,
}

/// The newest scans of one interface.
#[derive(Debug, Clone, Default)]
pub struct ScanLog {
    /// Oldest first, with the time of each.
    scans: VecDeque<(DateTime<Utc>, ScanReport)>,
    /// The monotonic start of our own last scan, also of one that gave no results.
    own_start: Option<Duration>,
}

impl ScanLog {
    pub fn own_start(&self) -> Option<Duration> {
        self.own_start
    }

    pub fn note_own_start(&mut self, mono: Duration) {
        self.own_start = Some(mono);
    }

    /// Keeps `rep`, seen at `at`; only the newest [`limits::SCANS_MERGED`] scans stay.
    pub fn push(&mut self, at: DateTime<Utc>, rep: ScanReport) {
        self.scans.push_back((at, rep));
        while self.scans.len() > limits::SCANS_MERGED {
            self.scans.pop_front();
        }
    }

    /// The list at `now`. `last` is the scan that the live state calls the last one: when the log
    /// does not end with it (the store dropped the record), it counts as a scan at `now`.
    pub fn merged(&self, last: &ScanReport, now: DateTime<Utc>) -> MergedScan {
        let mut scans: Vec<(DateTime<Utc>, &ScanReport)> = self.scans.iter().map(|(at, r)| (*at, r)).collect();
        if scans.last().is_none_or(|(_, r)| *r != last) {
            scans.push((now, last));
        }
        merge(&scans, now)
    }
}

/// The list of a live state that has no log of the scans: `last` alone.
pub fn merged_last_only(last: &ScanReport) -> MergedScan {
    let sightings = vec![Sighting { age_s: 0, in_last: true }; last.bss.len()];
    MergedScan { report: last.clone(), sightings }
}

/// The newest sighting of one network.
struct Seen<'a> {
    /// The scan, and the place of the network in it.
    scan: usize,
    place: usize,
    at: DateTime<Utc>,
    /// `None`: no BSSID that names an access point. Such a row is never the same network as another one,
    /// and it is of the last scan: of an older one, no one can tell whether the last scan has it too.
    ap: Option<[u8; 6]>,
    bss: &'a ScanBss,
}

/// `scans` is oldest first and ends with the last scan, which always counts.
fn merge(scans: &[(DateTime<Utc>, &ScanReport)], now: DateTime<Utc>) -> MergedScan {
    let Some(&(_, last)) = scans.last() else {
        return MergedScan { report: ScanReport::default(), sightings: Vec::new() };
    };
    let newest = scans.len() - 1;
    let limit = TimeDelta::seconds(limits::SCAN_AGE_LIMIT_S);
    // Each known BSSID once.
    let mut seen: Vec<Seen> = Vec::new();
    for (i, (at, rep)) in scans.iter().enumerate() {
        if i < newest && now - *at > limit {
            continue;
        }
        for (n, b) in rep.bss.iter().enumerate() {
            let ap = mac_octets(&b.bssid);
            if ap.is_none() && i < newest {
                continue;
            }
            // A newer scan replaces the values of the same BSSID: channel and signal change.
            match seen.iter_mut().find(|s| ap.is_some() && s.ap == ap) {
                // Twice in one scan: the first place, the last values.
                Some(slot) => *slot = Seen { scan: i, place: if slot.scan == i { slot.place } else { n }, at: *at, ap, bss: b },
                None => seen.push(Seen { scan: i, place: n, at: *at, ap, bss: b }),
            }
        }
    }
    // The networks of the last scan keep their order; the others follow, the newest sighting first.
    let (mut here, mut gone): (Vec<_>, Vec<_>) = seen.into_iter().partition(|s| s.scan == newest);
    here.sort_by_key(|s| s.place);
    gone.sort_by_key(|s| std::cmp::Reverse(s.scan));
    let rows: Vec<_> = here.into_iter().chain(gone).collect();
    let age = |at: &DateTime<Utc>| u32::try_from((now - *at).num_seconds().max(0)).unwrap_or(u32::MAX);
    let sightings = rows.iter().map(|s| Sighting { age_s: age(&s.at), in_last: s.scan == newest }).collect();
    let bss = rows.into_iter().map(|s| s.bss.clone()).collect();
    MergedScan { report: ScanReport { bss, iface: last.iface.clone(), fresh: last.fresh, reason: last.reason.clone() }, sightings }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The access points of the tests by a short name. A text that is no MAC is a missing BSSID (task 0700).
    const APS: [(&str, &str); 7] = [
        ("a", "02:00:00:00:00:0a"),
        ("b", "02:00:00:00:00:0b"),
        ("c", "02:00:00:00:00:0c"),
        ("d", "02:00:00:00:00:0d"),
        ("e", "02:00:00:00:00:0e"),
        ("old", "02:00:00:00:00:01"),
        ("x", "02:00:00:00:00:02"),
    ];
    fn bss(id: &str, ch: u32) -> ScanBss {
        let bssid = APS.iter().find(|(name, _)| *name == id).unwrap().1;
        ScanBss { bssid: bssid.into(), channel: Some(ch), ..Default::default() }
    }
    fn scan(list: &[(&str, u32)]) -> ScanReport {
        ScanReport { iface: "w".into(), bss: list.iter().map(|&(i, c)| bss(i, c)).collect(), fresh: true, reason: None }
    }
    fn at(mins_ago: i64, now: DateTime<Utc>) -> DateTime<Utc> {
        now - TimeDelta::minutes(mins_ago)
    }
    fn ids(m: &MergedScan) -> Vec<(&str, bool)> {
        let name = |b: &ScanBss| APS.iter().find(|(_, mac)| *mac == b.bssid).unwrap().0;
        m.report.bss.iter().zip(&m.sightings).map(|(b, s)| (name(b), s.in_last)).collect()
    }

    /// Task 0700 f4: a platform can hide the BSSID. Two networks without one are two rows, each at its
    /// place in the last scan; a known BSSID is still one row. Such a row of an older scan (channel 3)
    /// is not in the list.
    #[test]
    fn two_networks_without_a_bssid_stay_two_rows() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let row = |bssid: &str, ch| ScanBss { bssid: bssid.into(), channel: Some(ch), ..Default::default() };
        let of = |bss| ScanReport { iface: "w".into(), bss, fresh: true, reason: None };
        const AP: &str = "02:00:00:00:00:0a";
        for missing in ["", "02:00:00:00:00:00", "00:00:00:00:00:00"] {
            let mut log = ScanLog::default();
            log.push(at(10, now), of(vec![row(missing, 3), row(AP, 4)]));
            let last = of(vec![row(missing, 1), row(AP, 6), row(missing, 11)]);
            log.push(at(0, now), last.clone());
            let m = log.merged(&last, now);
            let rows: Vec<_> = m.report.bss.iter().zip(&m.sightings).map(|(b, s)| (b.channel, s.in_last)).collect();
            assert_eq!(rows, [(Some(1), true), (Some(6), true), (Some(11), true)], "{missing:?}");
        }
    }

    #[test]
    fn a_network_older_than_the_age_limit_is_gone_and_the_newest_values_win() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let mut log = ScanLog::default();
        log.push(at(70, now), scan(&[("old", 1), ("c", 6)]));
        log.push(at(20, now), scan(&[("c", 6)]));
        let last = scan(&[("c", 11)]);
        log.push(at(5, now), last.clone());
        let m = log.merged(&last, now);
        assert_eq!(ids(&m), [("c", true)], "old was seen 70 min ago: gone");
        assert_eq!(m.report.bss[0].channel, Some(11), "the same BSSID takes its newest channel");
        assert_eq!(m.sightings[0].age_s, 300);
    }

    #[test]
    fn only_the_newest_scans_are_kept_and_an_empty_last_scan_marks_everything_missing() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let mut log = ScanLog::default();
        for (n, id) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
            log.push(at(50 - 10 * n as i64, now), scan(&[(id, 1)]));
        }
        let empty = scan(&[]);
        log.push(at(0, now), empty.clone());
        let m = log.merged(&empty, now);
        // The log keeps 4 scans (c, d, e and the empty one); a and b left it. Newest sighting first.
        assert_eq!(ids(&m), [("e", false), ("d", false), ("c", false)]);
    }

    #[test]
    fn a_scan_that_the_log_lacks_counts_as_the_last_one_and_the_last_scan_always_stays() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let last = scan(&[("x", 1)]);
        let m = ScanLog::default().merged(&last, now);
        assert_eq!(ids(&m), [("x", true)]);
        let mut log = ScanLog::default();
        log.push(at(300, now), last.clone());
        let m = log.merged(&last, now);
        assert_eq!(ids(&m), [("x", true)], "a scan task that stopped still shows its last scan");
        assert_eq!(m.sightings[0].age_s, 300 * 60);
    }
}
