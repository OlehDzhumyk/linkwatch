//! Tests of the Statistics route (`api/stats.rs`): the default period of a client that sends no `end`.

use crate::live::Live;
use crate::model::{IfaceRole, LinkState, PathState, Record};
use crate::store::synth::{self, SynthSession};
use crate::test_util::*;
use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};
use std::path::Path;

fn good_wifi_line() -> Vec<Record> {
    let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let s = serde_json::json!({
        "iface": "wlo1", "role": IfaceRole::Wifi, "link": link, "net": {"ok": 3, "of": 3},
        "gw": {"ok": true}, "rx_delta": 0, "tx_delta": 0, "speedtest_active": false, "state": PathState::Ok,
    });
    vec![Record::Sample(serde_json::from_value(s).unwrap())]
}

fn at(day: NaiveDate, hour: u32) -> DateTime<Utc> {
    DateTime::from_naive_utc_and_offset(day.and_hms_opt(hour, 0, 0).unwrap(), Utc)
}

/// A running session: a good line at each of `lines`, no `finish`-time summary. The summary of
/// `summarized` (a day that is over) is built, as the service does shortly after UTC midnight.
fn write_session(data: &Path, lines: &[DateTime<Utc>], summarized: NaiveDate) {
    let meta = synth::meta("s1", lines[0]);
    let mut s = SynthSession::create(data, &meta, lines[0]).unwrap();
    for t in lines {
        s.write(*t, good_wifi_line());
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    assert!(crate::session::daily::build_and_write(&dir, summarized).unwrap(), "a summary of {summarized}");
}

/// Task 0522 r2/r3 (review f1): a client that sends no `end` (the UI never does) gets a period
/// that ends today while today is in progress and the period still holds the last summary day
/// (Week, Month). Day ends on the last full day, so it shows numbers. With no line today it ends
/// on the last summary day. An explicit `end` is not changed. Month on the 1st: lw-session tests.
#[tokio::test]
async fn the_default_end_is_today_while_today_is_in_progress() {
    let today = Utc::now().date_naive();
    let yesterday = today.checked_sub_days(Days::new(1)).unwrap();
    let explicit = format!("period=week&end={yesterday}");
    // Month on the 1st shows the last month (it holds the last summary day); else to today.
    let (month_to, month_today, month_total) = if today.day() == 1 { (yesterday, 0, yesterday.day()) } else { (today, 1, today.day()) };
    // (name, line times, query, expected `to`, expected days.today, expected days.total)
    let cases = [
        ("day 2: day 1 summarized, lines today", vec![at(yesterday, 12), at(today, 0)], "period=week", today, 1, 7),
        ("month period, same data", vec![at(yesterday, 12), at(today, 0)], "period=month", month_to, month_today, month_total),
        ("no line today: the last summary day", vec![at(yesterday, 12)], "period=week", yesterday, 0, 7),
        // Review f1: Day has no numbers for today, so the default is the last full day.
        ("Day, lines today: the last full day", vec![at(yesterday, 12), at(today, 0)], "period=day", yesterday, 0, 1),
        ("Day, no line today", vec![at(yesterday, 12)], "period=day", yesterday, 0, 1),
        ("explicit end stays", vec![at(yesterday, 12), at(today, 0)], explicit.as_str(), yesterday, 0, 7),
    ];
    for (name, lines, query, to, want_today, want_total) in cases {
        let d = tempfile::tempdir().unwrap();
        let (data, lines) = (d.path().to_path_buf(), lines.clone());
        // The synthetic writer blocks on its own runtime: not on a runtime thread.
        tokio::task::spawn_blocking(move || write_session(&data, &lines, yesterday)).await.unwrap();
        let (addr, stop) = start(Live::new(), d.path().to_path_buf(), None).await;
        let (code, body) = get(addr, &format!("/api/stats?{query}")).await;
        let _ = stop.send(());
        let v = json(&body);
        assert_eq!(code, 200, "{name}: {body}");
        assert_eq!(v["to"], to.to_string(), "{name}: {body}");
        assert_eq!(v["days"]["today"], want_today, "{name}: {body}");
        assert_eq!(v["days"]["total"], want_total, "{name}: {body}");
        assert!(!v["paths"].as_array().unwrap().is_empty(), "{name}: the default view shows real numbers: {body}");
        let from: NaiveDate = v["from"].as_str().unwrap().parse().unwrap();
        assert!(from <= to, "{name}: from {from} after to {to}");
    }
}
