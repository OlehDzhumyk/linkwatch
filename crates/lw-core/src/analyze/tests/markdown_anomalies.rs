//! The Markdown anomaly list: when it cuts, it keeps the longest periods and says how many it left out.
use super::*;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 2, 0, 0, 0).unwrap()
}

/// A report with one anomaly of one metric per `(start_min, len_min)` row. The peak is the row
/// index, so each output line names its row.
fn report(rows: &[(i64, i64)]) -> Report {
    let mut r = Analyzer::new(Opts::default()).finish(&[]);
    r.anomalies = rows
        .iter()
        .enumerate()
        .map(|(i, &(start_min, len_min))| {
            let start = t0() + Duration::minutes(start_min);
            let end = start + Duration::minutes(len_min);
            Anomaly { iface: "wlo1".into(), metric: "channel busy".into(), start, end, peak: i as f64, baseline: 1.0 }
        })
        .collect();
    r
}

/// `n` rows, 200 minutes apart in list order. The lengths are 1..=150 in an order that is not
/// the list order (37 is coprime to 150), so length, peak, start and position differ.
fn scrambled(n: usize) -> Vec<(i64, i64)> {
    (0..n).map(|i| (200 * i as i64, (i as i64 * 37) % 150 + 1)).collect()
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
    let rows = scrambled(150);
    let md = to_markdown(&report(&rows));
    // The 100 longest lengths are 51..=150 minutes. Those rows, in list order.
    let want: Vec<usize> = (0..150).filter(|&i| rows[i].1 > 50).collect();
    assert_eq!(want.len(), 100);
    assert_eq!(listed_peaks(&md), want, "the 100 longest, in list order:\n{md}");
    assert!(
        md.contains("\n- … 50 more anomalies not shown (the longest 100 are listed)\n"),
        "the last line counts the omitted anomalies:\n{md}"
    );
}

#[test]
fn equal_lengths_keep_the_earlier_start_when_the_list_is_cut() {
    // 101 rows: 50 last 10 minutes, 51 last 5 minutes, and the starts are not in list order.
    // The cut keeps 50 of the 5-minute rows and drops the one with the latest start (row 87).
    let rows: Vec<(i64, i64)> = (0..101i64).map(|i| (200 * ((i * 29) % 101), if (i * 37) % 101 < 50 { 10 } else { 5 })).collect();
    let dropped = (0..101).filter(|&i| rows[i].1 == 5).max_by_key(|&i| rows[i].0).expect("a 5-minute row");
    assert_eq!(dropped, 87);
    let want: Vec<usize> = (0..101).filter(|&i| i != dropped).collect();
    let md = to_markdown(&report(&rows));
    assert_eq!(listed_peaks(&md), want, "{md}");
    assert!(md.contains("\n- … 1 more anomaly not shown (the longest 100 are listed)\n"), "{md}");
}

#[test]
fn a_list_of_one_hundred_or_fewer_is_printed_whole_with_no_note() {
    let rows = scrambled(100);
    let md = to_markdown(&report(&rows));
    assert_eq!(listed_peaks(&md), (0..100).collect::<Vec<usize>>());
    assert!(!md.contains("not shown"), "{md}");
}
