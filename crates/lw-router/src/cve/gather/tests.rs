use super::*;
use crate::cve::saved::{BUNDLE_FILE, KEV_FILE, RECORDS_FILE, Store, write_bundle};
use crate::cve::test_util::{Fake, KEY, Reply, feed, healthy, kind, ok, page, record, records, verdict};
use crate::vuln::products::ArcherModel;
use crate::vuln::test_util::now;
use crate::vuln::types::{Cause, CveVerdict, Source, SourceStatus};
use chrono::TimeDelta;
use std::path::PathBuf;
use tempfile::TempDir;

const GREEN: CveVerdict = CveVerdict::NoKnownAffecting;

fn hours_ago(hours: i64) -> DateTime<Utc> {
    now() - TimeDelta::hours(hours)
}

fn offline() -> Fake<impl Fn(&str) -> Reply + Sync> {
    Fake::new(|_: &str| Reply::Fail("connection refused"))
}

/// A host whose last complete check of RouterOS was at `at`, with 3 records.
async fn host_checked_at(at: DateTime<Utc>) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let got = gather(&healthy(records(0..3)), dir.path(), &ProductId::Routeros, None, at).await;
    assert_eq!((got.data.records.len(), got.requested, got.notes), (3, true, vec![]));
    dir
}

/// A bundle of a fetch at `at` with the records of these numbers.
async fn add_bundle(dir: &TempDir, at: DateTime<Utc>, ids: std::ops::Range<u32>) {
    let set = fetch_only(&healthy(records(ids)), &ProductId::Routeros, None, at).await.data;
    std::fs::create_dir_all(dir.path().join("cve")).unwrap();
    write_bundle(&file(dir, BUNDLE_FILE), &set).unwrap();
}

fn file(dir: &TempDir, name: &str) -> PathBuf {
    dir.path().join("cve").join(name)
}

async fn check(dir: &TempDir, net: &impl Transport) -> Gathered {
    gather(net, dir.path(), &ProductId::Routeros, None, now()).await
}

fn kinds(net: &Fake<impl Fn(&str) -> Reply + Sync>) -> Vec<&'static str> {
    net.sent().iter().map(|s| kind(&s.url)).collect()
}

fn source(data: &RecordSet, source: Source) -> &SourceStatus {
    data.sources.iter().find(|s| s.source == source).unwrap()
}

#[tokio::test(start_paused = true)]
async fn the_age_of_the_saved_records_decides_about_a_request() {
    for (name, at, sent) in [
        ("1 hour", hours_ago(1), 0),
        ("24 hours", hours_ago(24), 0),
        ("25 hours", hours_ago(25), 3),
        ("a date in the future", hours_ago(-1), 3),
    ] {
        let dir = host_checked_at(at).await;
        let net = healthy(records(0..4));
        let got = check(&dir, &net).await;
        assert_eq!((net.sent().len(), got.requested), (sent, sent > 0), "{name}");
        assert_eq!(got.data.records.len(), if sent > 0 { 4 } else { 3 }, "{name}");
        assert_eq!(verdict(&got.data), (GREEN, vec![]), "{name}");
        assert!(got.data.kev.is_some(), "{name}");
    }
}

/// Each fetch that is not complete keeps the saved file as it is, byte by byte.
#[tokio::test(start_paused = true)]
async fn a_fetch_that_is_not_complete_replaces_nothing() {
    type Answer = fn(&str) -> Reply;
    let cases: [(&str, Answer); 6] = [
        ("no connection", |_| Reply::Fail("connection refused")),
        ("too slow", |_| Reply::Drip),
        ("one query fails", |k| if k == "R1" { ok(page(2, &records(0..2))) } else { Reply::Is(503, vec![]) }),
        ("fewer records than the total", |_| ok(page(9, &records(0..2)))),
        ("HTML", |_| ok(b"<html></html>".to_vec())),
        ("no records at all", |_| ok(page(0, &[]))),
    ];
    for (name, answer) in cases {
        let dir = host_checked_at(hours_ago(48)).await;
        let before = std::fs::read(file(&dir, RECORDS_FILE)).unwrap();
        let net = Fake::new(move |url: &str| answer(kind(url)));
        let got = check(&dir, &net).await;
        assert_eq!(std::fs::read(file(&dir, RECORDS_FILE)).unwrap(), before, "{name}");
        assert!(got.requested && !got.notes.is_empty(), "{name}");
        // Nothing arrived: the saved records stand in, with their date. A part of an answer does not.
        let stands_in = matches!(name, "no connection" | "too slow" | "HTML" | "no records at all");
        assert_eq!(got.data.records.len(), 3, "{name}: each saved record is still in the list");
        assert_eq!(verdict(&got.data).0 == GREEN, stands_in, "{name}");
        let as_of = source(&got.data, Source::NvdCpe).as_of;
        assert_eq!(as_of == Some(hours_ago(48)), stands_in, "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn without_an_answer_and_without_a_file_there_is_no_data() {
    let dir = tempfile::tempdir().unwrap();
    let got = check(&dir, &offline()).await;
    assert_eq!(verdict(&got.data).1.first(), Some(&Cause::NoData));
    assert_eq!(got.notes.len(), 3, "each source has its note: {:?}", got.notes);
    let got = offline_records(dir.path(), &ProductId::Routeros, now()).await;
    assert_eq!((verdict(&got.data).0, verdict(&got.data).1[0], got.requested), (CveVerdict::CannotTell, Cause::NoData, false));
    assert!(!dir.path().join("cve").exists(), "a check without records makes no folder");
}

/// The rows of §7.4 for a host without Internet: `(bundle age in days, green, data_old)`.
#[tokio::test(start_paused = true)]
async fn an_offline_host_uses_a_bundle_with_its_date() {
    for (days, green) in [(5, true), (45, false), (-1, false)] {
        let dir = tempfile::tempdir().unwrap();
        add_bundle(&dir, now() - TimeDelta::days(days), 0..2).await;
        for got in [check(&dir, &offline()).await, offline_records(dir.path(), &ProductId::Routeros, now()).await] {
            let as_of = (days >= 0).then(|| now() - TimeDelta::days(days));
            let want = if green { (GREEN, vec![]) } else { (CveVerdict::CannotTell, vec![Cause::DataOld]) };
            assert_eq!(verdict(&got.data), want, "{days} days");
            assert_eq!(source(&got.data, Source::Bundle).as_of, as_of, "{days} days");
            assert!(source(&got.data, Source::Kev).as_of.is_some(), "{days} days: the CISA list keeps its date");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn the_newest_of_the_saved_records_and_the_bundle_is_used() {
    // (age of the saved records, age of the bundle, records in use). The saved set has 3, the bundle
    // has 2, and 1 of them is in both. With a file of the future no file is the newest: all 4 count.
    for (saved, bundle, want) in [(48, 72, 3), (72, 48, 2), (48, -48, 4), (-48, 48, 4), (1080, -48, 4), (-48, 1080, 4)] {
        let dir = host_checked_at(hours_ago(saved)).await;
        add_bundle(&dir, hours_ago(bundle), 2..4).await;
        // The CISA list has its own test.
        std::fs::remove_file(file(&dir, KEV_FILE)).unwrap();
        let got = offline_records(dir.path(), &ProductId::Routeros, now()).await;
        assert_eq!(got.data.records.len(), want, "saved {saved} h, bundle {bundle} h");
        // A file of the future: the clock is wrong, so we do not know the age of the other file.
        let late = [(saved, RECORDS_FILE), (bundle, BUNDLE_FILE)].into_iter().find(|(age, _)| *age < 0);
        let verdict_wanted = if late.is_some() { (CveVerdict::CannotTell, vec![Cause::DataOld]) } else { (GREEN, vec![]) };
        assert_eq!(verdict(&got.data), verdict_wanted, "saved {saved} h, bundle {bundle} h");
        let named: Vec<bool> = got.notes.iter().map(|note| late.is_some_and(|(_, name)| note.contains(name))).collect();
        assert_eq!(named, if late.is_some() { vec![true] } else { vec![] }, "{:?}", got.notes);
    }
}

/// The clock of the host fell back. The saved records look fresh, but a file has a later date.
#[tokio::test(start_paused = true)]
async fn a_file_of_the_future_makes_a_request() {
    let dir = host_checked_at(hours_ago(1)).await;
    add_bundle(&dir, hours_ago(-1000), 0..2).await;
    let net = healthy(records(0..4));
    let got = check(&dir, &net).await;
    assert_eq!((net.sent().len(), got.data.records.len(), verdict(&got.data)), (3, 4, (GREEN, vec![])));
    // Without an answer the age stays unknown, and a CVE that the bundle does not have stays found.
    let affected = healthy(vec![record("CVE-2026-1009", "7.21")]);
    gather(&affected, dir.path(), &ProductId::Routeros, None, now() + TimeDelta::hours(30)).await;
    let later = gather(&offline(), dir.path(), &ProductId::Routeros, None, now() + TimeDelta::hours(31)).await;
    assert!(later.requested);
    assert_eq!(verdict(&later.data), (CveVerdict::UpdateSoon, vec![Cause::DataOld]));
}

/// The host went to an earlier day. No local file is the newest then, so a CVE of each file counts.
#[tokio::test(start_paused = true)]
async fn with_a_wrong_clock_no_file_hides_a_cve_of_the_other_one() {
    let (yes, no) = (|| record("CVE-2026-1000", "7.21"), || record("CVE-2026-1000", "7.12"));
    let other = || record("CVE-2026-1001", "7.12");
    let attacked = || {
        let mut record = yes();
        record["cisaExploitAdd"] = "2026-04-01".into();
        record
    };
    let (act_now, soon, cannot_tell) = (CveVerdict::ActNow, CveVerdict::UpdateSoon, CveVerdict::CannotTell);
    // The records of the older file and of the late file, the file whose CISA list has the CVE, and the result.
    let cases = [
        ("only the late file has it", vec![other()], vec![yes(), other()], "", soon),
        ("only the older file has it", vec![yes()], vec![other()], "", soon),
        ("the late file says not affected", vec![yes()], vec![no()], "", cannot_tell),
        ("the late file says affected", vec![no()], vec![yes()], "", soon),
        ("the CISA list of the late file", vec![other()], vec![yes()], "late", act_now),
        ("the CISA list of the older file", vec![yes()], vec![other()], "older", act_now),
        ("the CISA list of the older file, a CVE of both", vec![yes()], vec![yes()], "older", act_now),
        ("the CISA date in the older record", vec![attacked()], vec![yes()], "", act_now),
    ];
    for (name, older, late, listed, want) in cases {
        for late_is_the_bundle in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir(dir.path().join("cve")).unwrap();
            let store = Store::new(dir.path());
            for (file_name, records, age) in [("older", &older, 1), ("late", &late, -48)] {
                let list = if listed == file_name { feed(&["CVE-2026-1000"]) } else { feed(&["CVE-2020-0001"]) };
                let total = u32::try_from(records.len()).unwrap();
                let net = Fake::new(|url: &str| ok(if kind(url) == "R3" { list.clone() } else { page(total, records) }));
                let set = fetch_only(&net, &ProductId::Routeros, None, hours_ago(age)).await.data;
                if late_is_the_bundle == (file_name == "late") {
                    write_bundle(&file(&dir, BUNDLE_FILE), &set).unwrap();
                } else {
                    store.save_records(&set).unwrap();
                }
            }
            // A list of the same wrong day must not replace what the two files say.
            store.save_kev(&KevList { as_of: hours_ago(1), entries: BTreeMap::new() }).unwrap();
            let before = [RECORDS_FILE, BUNDLE_FILE].map(|name| std::fs::read(file(&dir, name)).unwrap());
            for got in [check(&dir, &offline()).await, offline_records(dir.path(), &ProductId::Routeros, now()).await] {
                assert_eq!(verdict(&got.data), (want, vec![Cause::DataOld]), "{name}, the bundle is late: {late_is_the_bundle}");
            }
            let after = [RECORDS_FILE, BUNDLE_FILE].map(|name| std::fs::read(file(&dir, name)).unwrap());
            assert!(before == after, "{name}: the union is not saved");
        }
    }
}

/// The late file came from a fetch without the CISA list. The list of the other file, or the list of
/// this host, still says which CVE is used in attacks.
#[tokio::test(start_paused = true)]
async fn with_a_wrong_clock_a_missing_cisa_list_comes_from_the_other_file() {
    let affected = || ok(page(1, &[record("CVE-2026-1000", "7.21")]));
    let without_list = Fake::new(move |url: &str| if kind(url) == "R3" { Reply::Fail("connection refused") } else { affected() });
    let with_list = Fake::new(move |url: &str| if kind(url) == "R3" { ok(feed(&["CVE-2026-1000"])) } else { affected() });
    for in_the_saved_records in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("cve")).unwrap();
        let late = fetch_only(&without_list, &ProductId::Routeros, None, hours_ago(-48)).await.data;
        write_bundle(&file(&dir, BUNDLE_FILE), &late).unwrap();
        gather(&with_list, dir.path(), &ProductId::Routeros, None, hours_ago(1)).await;
        std::fs::remove_file(file(&dir, if in_the_saved_records { KEV_FILE } else { RECORDS_FILE })).unwrap();
        let got = offline_records(dir.path(), &ProductId::Routeros, now()).await;
        assert_eq!(verdict(&got.data), (CveVerdict::ActNow, vec![Cause::DataOld]), "in the saved records: {in_the_saved_records}");
        assert!(kev_status(&got.data).is_some_and(|status| status.ok), "in the saved records: {in_the_saved_records}");
    }
}

/// An empty answer about an Archer model can be true, but the saved records say more.
#[tokio::test(start_paused = true)]
async fn an_empty_answer_does_not_hide_the_saved_records_of_an_archer() {
    let archer = ProductId::Archer(ArcherModel::parse("ax21").unwrap());
    let dir = tempfile::tempdir().unwrap();
    gather(&healthy(records(0..1)), dir.path(), &archer, None, hours_ago(25)).await;
    let got = gather(&healthy(vec![]), dir.path(), &archer, None, now()).await;
    assert_eq!((got.data.records.len(), source(&got.data, Source::NvdCpe).as_of), (1, Some(hours_ago(25))));
}

/// The CISA list has a date too. It is the only witness when the last fetch of the records failed.
#[tokio::test(start_paused = true)]
async fn a_cisa_list_of_the_future_makes_the_records_old() {
    let dir = host_checked_at(hours_ago(1)).await;
    Store::new(dir.path()).save_kev(&KevList { as_of: hours_ago(-1000), entries: BTreeMap::new() }).unwrap();
    let got = offline_records(dir.path(), &ProductId::Routeros, now()).await;
    assert_eq!(verdict(&got.data), (CveVerdict::CannotTell, vec![Cause::DataOld]));
    assert!(got.notes.len() == 1 && got.notes[0].starts_with(KEV_FILE), "{:?}", got.notes);
}

/// A found CVE stays found (spec §4.5): a part of an answer, or an empty one, does not remove it.
#[tokio::test(start_paused = true)]
async fn a_saved_cve_stays_found_when_a_fetch_is_not_complete() {
    type Answer = fn(&str) -> Reply;
    type Want = (CveVerdict, Vec<Cause>);
    let (affected, incomplete) = (CveVerdict::UpdateSoon, vec![Cause::DataIncomplete]);
    let cases: [(&str, Answer, Want, usize); 4] = [
        (
            "R1 fails, R2 is whole without the CVE",
            |k| if k == "R1" { Reply::Is(503, vec![]) } else { ok(page(2, &records(5..7))) },
            (affected, incomplete.clone()),
            3,
        ),
        // The new content counts: NVD says now that 7.20 is not affected.
        (
            "the CVE is in the part",
            |k| if k == "R1" { ok(page(9, &records(0..1))) } else { Reply::Is(503, vec![]) },
            (CveVerdict::CannotTell, incomplete.clone()),
            1,
        ),
        ("both are empty", |_| ok(page(0, &[])), (affected, vec![]), 1),
        // Something arrived, so the date of the saved records does not stand for all.
        ("both have only an entry that is not readable", |_| ok(page(0, &[record("x", "7.12")])), (affected, incomplete), 1),
    ];
    for (name, answer, want, count) in cases {
        let dir = tempfile::tempdir().unwrap();
        gather(&healthy(vec![record("CVE-2026-1000", "7.21")]), dir.path(), &ProductId::Routeros, None, hours_ago(25)).await;
        let before = std::fs::read(file(&dir, RECORDS_FILE)).unwrap();
        let got = check(&dir, &Fake::new(move |url: &str| answer(kind(url)))).await;
        assert_eq!((verdict(&got.data), got.data.records.len()), (want, count), "{name}");
        assert_eq!(std::fs::read(file(&dir, RECORDS_FILE)).unwrap(), before, "{name}: the union is not saved");
    }
}

#[tokio::test(start_paused = true)]
async fn a_file_of_another_product_is_not_used() {
    let archer = ProductId::Archer(ArcherModel::parse("ax21").unwrap());
    let dir = host_checked_at(hours_ago(1)).await;
    add_bundle(&dir, hours_ago(1), 0..2).await;
    let got = gather(&offline(), dir.path(), &archer, None, now()).await;
    assert_eq!((got.data.product.clone(), got.data.records.len()), (archer.clone(), 0));
    // A complete fetch of the other product takes the place of the file.
    let got = gather(&healthy(records(0..1)), dir.path(), &archer, None, now()).await;
    assert_eq!(got.data.records.len(), 1);
    assert_eq!(Store::new(dir.path()).records().unwrap().unwrap().product, archer);
}

/// An unreadable file counts as absent, with a note.
#[tokio::test(start_paused = true)]
async fn a_damaged_file_counts_as_absent() {
    for name in [RECORDS_FILE, KEV_FILE, BUNDLE_FILE] {
        let dir = host_checked_at(hours_ago(1)).await;
        add_bundle(&dir, hours_ago(1), 0..3).await;
        let bytes = std::fs::read(file(&dir, name)).unwrap();
        std::fs::write(file(&dir, name), &bytes[..bytes.len() / 2]).unwrap();
        let got = check(&dir, &healthy(records(0..3))).await;
        assert_eq!(verdict(&got.data).0, GREEN, "{name}");
        assert_eq!(got.notes.len(), 1, "{name}: {:?}", got.notes);
        assert!(got.notes[0].contains(name), "{name}: {:?}", got.notes);
    }
}

#[tokio::test(start_paused = true)]
async fn the_cisa_list_has_its_own_day() {
    // A fetch without the list, then the list is asked for alone.
    let dir = tempfile::tempdir().unwrap();
    let no_kev = Fake::new(|url: &str| if kind(url) == "R3" { Reply::Is(503, vec![]) } else { ok(page(3, &records(0..3))) });
    let got = gather(&no_kev, dir.path(), &ProductId::Routeros, None, hours_ago(2)).await;
    assert_eq!((got.data.kev.clone(), verdict(&got.data).0), (None, GREEN));
    assert!(!source(&got.data, Source::Kev).ok);
    let net = Fake::new(|_: &str| ok(feed(&["CVE-2026-1001", "CVE-2020-0001"])));
    let got = check(&dir, &net).await;
    assert_eq!((kinds(&net), got.requested), (vec!["R3"], true));
    let listed: Vec<_> = got.data.kev.clone().unwrap().into_keys().collect();
    assert_eq!(listed, ["CVE-2026-1001"], "only the entries of our records");
    let kev = source(&got.data, Source::Kev);
    assert_eq!((kev.ok, kev.received, kev.total), (true, 2, 2));
    assert_eq!(got.data.sources.len(), 3);

    // Another product takes the list of the same day from the file.
    let net = healthy(records(0..1));
    let got = gather(&net, dir.path(), &ProductId::Openwrt, None, now()).await;
    assert_eq!(kinds(&net), ["R2", "R1"]);
    assert!(got.data.kev.is_some());

    // The list does not answer: "used in attacks" was not checked. It never stops the records.
    let net = Fake::new(|url: &str| if kind(url) == "R3" { Reply::Drip } else { ok(page(3, &records(0..3))) });
    let got = gather(&net, dir.path(), &ProductId::Openwrt, None, now() + TimeDelta::hours(30)).await;
    assert_eq!((got.data.kev, got.data.records.len()), (None, 3));
}

/// No space, or a folder that is not ours: the check goes on without a file.
#[tokio::test(start_paused = true)]
async fn a_check_goes_on_when_nothing_can_be_saved() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("cve"), b"a file in place of the folder").unwrap();
    let got = check(&dir, &healthy(records(0..3))).await;
    assert_eq!(verdict(&got.data).0, GREEN);
    assert!(got.notes.iter().any(|n| n.contains("records.json.gz")) && got.notes.iter().any(|n| n.contains("kev.json")), "{:?}", got.notes);
}

#[tokio::test(start_paused = true)]
async fn two_checks_at_the_same_time_leave_whole_files() {
    let dir = tempfile::tempdir().unwrap();
    let (one, two) = (healthy(records(0..3)), healthy(records(0..500)));
    for _ in 0..5 {
        let (a, b) = tokio::join!(
            gather(&one, dir.path(), &ProductId::Routeros, None, now()),
            gather(&two, dir.path(), &ProductId::Openwrt, None, now())
        );
        assert_eq!((a.data.records.len(), b.data.records.len()), (3, 500));
        assert!(a.notes.is_empty() && b.notes.is_empty(), "{:?} {:?}", a.notes, b.notes);
        let saved = Store::new(dir.path()).records().unwrap().unwrap();
        assert_eq!(saved.records.len(), if saved.product == ProductId::Routeros { 3 } else { 500 });
        assert_eq!(std::fs::read_dir(dir.path().join("cve")).unwrap().count(), 2);
    }
}

/// The journal, the file names and the saved files hold no key. The notes do not name the router.
#[tokio::test(start_paused = true)]
async fn no_note_names_the_router_or_the_key() {
    let archer = ProductId::Archer(ArcherModel::parse("ax21").unwrap());
    let answers: [fn(&str) -> Reply; 5] = [
        |_| Reply::Fail("connection refused"),
        |_| Reply::Drip,
        |_| Reply::Is(403, b"archer ax21".to_vec()),
        |_| ok(b"{\"archer ax21\": 1".to_vec()),
        |_| ok(page(3, &[record("CVE-2026-1000", "archer ax21")])),
    ];
    for answer in answers {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("cve")).unwrap();
        for name in [RECORDS_FILE, KEV_FILE, BUNDLE_FILE] {
            std::fs::write(file(&dir, name), b"{\"format\":1,\"archer ax21\":1}").unwrap();
        }
        let net = Fake::new(move |url: &str| answer(kind(url)));
        let got = gather(&net, dir.path(), &archer, Some(KEY), now()).await;
        assert!(got.notes.len() >= 5, "{:?}", got.notes);
        for note in &got.notes {
            let low = note.to_lowercase();
            let words = ["archer", "ax21", "tp-link", "nvd-key", "virtualmatch", "keywordsearch"];
            assert!(!words.iter().any(|w| low.contains(w)) && !low.contains(&*dir.path().to_string_lossy()), "{note}");
        }
    }
    let dir = tempfile::tempdir().unwrap();
    gather(&healthy(records(0..1)), dir.path(), &archer, Some(KEY), now()).await;
    let saved = crate::cve::files::unpack(&std::fs::read(file(&dir, RECORDS_FILE)).unwrap(), 1 << 20).unwrap();
    assert!(!String::from_utf8(saved).unwrap().contains(KEY));
}
