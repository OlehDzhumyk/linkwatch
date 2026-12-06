//! The Markdown anomaly list: when it cuts, it keeps the longest periods and says how many it left out.
use super::*;

/// `n` anomalies of one metric. Anomaly `i` lasts `i + 1` minutes and has peak `i`, so the
/// longest ones are the last ones in the list.
fn anomalies(n: usize) -> Report {
    let mut r = Analyzer::new(Opts::default()).finish(&[]);
    let t0 = Utc.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap();
    r.anomalies = (0..n)
        .map(|i| {
            let start = t0 + Duration::minutes(200 * i as i64);
            let end = start + Duration::minutes(i as i64 + 1);
            Anomaly { iface: "wlo1".into(), metric: "channel busy".into(), start, end, peak: i as f64, baseline: 1.0 }
        })
        .collect();
    r
}

/// The peak of each anomaly line of the Markdown section, in the order printed.
fn listed_peaks(md: &str) -> Vec<usize> {
    let section = md.split("## Anomalous periods").nth(1).expect("anomaly section");
    let section = section.split("\n## ").next().expect("section body");
    section
        .lines()
        .filter(|l| l.starts_with("- wlo1 channel busy"))
        .map(|l| {
            let peak = l.split("peak ").nth(1).and_then(|x| x.split(',').next()).expect("peak");
            peak.trim().parse::<f64>().expect("number") as usize
        })
        .collect()
}

#[test]
fn a_cut_list_keeps_the_longest_in_order_and_says_how_many_it_left_out() {
    let md = to_markdown(&anomalies(150));
    assert_eq!(listed_peaks(&md), (50..150).collect::<Vec<usize>>(), "the 100 longest, in list order:\n{md}");
    assert!(
        md.contains("\n- … 50 more anomalies not shown (the longest 100 are listed)\n"),
        "the last line counts the omitted anomalies:\n{md}"
    );
}

#[test]
fn equal_lengths_keep_the_earlier_start_when_the_list_is_cut() {
    // All 101 last 5 minutes. The list runs from the latest start to the earliest, so the
    // earliest starts are the ones at the end of the list; the cut drops the latest start.
    let mut r = anomalies(101);
    let t0 = Utc.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap();
    for (i, a) in r.anomalies.iter_mut().enumerate() {
        a.start = t0 + Duration::minutes(200 * (100 - i as i64));
        a.end = a.start + Duration::minutes(5);
    }
    let md = to_markdown(&r);
    assert_eq!(listed_peaks(&md), (1..=100).collect::<Vec<usize>>(), "{md}");
    assert!(md.contains("- … 1 more anomalies not shown"), "{md}");
}

#[test]
fn a_list_of_one_hundred_or_fewer_is_printed_whole_with_no_note() {
    let md = to_markdown(&anomalies(100));
    assert_eq!(listed_peaks(&md), (0..100).collect::<Vec<usize>>());
    assert!(!md.contains("not shown"), "{md}");
}
