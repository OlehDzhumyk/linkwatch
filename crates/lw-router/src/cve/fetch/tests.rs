use super::*;
use crate::cve::test_util::{Fake, Reply, feed, healthy, kind, ok, page, record, records, verdict};
use crate::vuln::test_util::now;
use crate::vuln::types::{Cause, CveVerdict, Source};
use serde_json::Value;

async fn nvd(net: &impl Transport) -> NvdFetch {
    fetch_nvd(net, &ProductId::Routeros, None, deadline_from_now(), now()).await
}

/// `(ok, received, total)` of R1 and R2.
fn counts(set: &RecordSet) -> [(bool, u32, u32); 2] {
    [Source::NvdCpe, Source::NvdKeyword].map(|source| {
        let status = set.sources.iter().find(|s| s.source == source).unwrap();
        (status.ok, status.received, status.total)
    })
}

/// A fake with one answer for each kind of request.
fn answers(answer: impl Fn(&str) -> Reply + Sync) -> Fake<impl Fn(&str) -> Reply + Sync> {
    Fake::new(move |url: &str| answer(kind(url)))
}

#[tokio::test(start_paused = true)]
async fn both_queries_merge_by_id() {
    let net = answers(|kind| match kind {
        "R1" => ok(page(2, &records(0..2))),
        _ => ok(page(2, &records(1..3))),
    });
    let got = nvd(&net).await;
    let ids: Vec<_> = got.set.records.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["CVE-2026-1000", "CVE-2026-1001", "CVE-2026-1002"]);
    assert_eq!(counts(&got.set), [(true, 2, 2), (true, 2, 2)]);
    assert!(got.set.sources.iter().all(|s| s.as_of == Some(now())));
    assert_eq!((got.set.product.clone(), got.notes), (ProductId::Routeros, vec![]));
    assert_eq!(verdict(&got.set), (CveVerdict::NoKnownAffecting, vec![]));
}

#[tokio::test(start_paused = true)]
async fn a_query_of_two_pages_is_complete() {
    let net = answers(|kind| match kind {
        "R1" => ok(page(2003, &records(0..2000))),
        "R1+" => ok(page(2003, &records(2000..2003))),
        _ => ok(page(2000, &records(0..2000))),
    });
    let got = nvd(&net).await;
    assert_eq!(counts(&got.set), [(true, 2003, 2003), (true, 2000, 2000)]);
    let kinds: Vec<_> = net.sent().iter().map(|s| kind(&s.url)).collect();
    assert_eq!(kinds, ["R2", "R1", "R1+"], "a query of exactly one page has no second request");
    assert_eq!(verdict(&got.set), (CveVerdict::NoKnownAffecting, vec![]));
}

/// Each doubt about the answers ends in "incomplete", never in a green result. `counts` are those of
/// R1; R2 is whole.
#[tokio::test(start_paused = true)]
async fn an_answer_that_is_not_whole_is_never_green() {
    type Answer = fn(&str) -> Reply;
    let two_pages = |second: Answer| -> Box<dyn Fn(&str) -> Reply + Sync> {
        Box::new(move |kind| if kind == "R1" { ok(page(2002, &records(0..2000))) } else { second(kind) })
    };
    let one_page = |first: Answer| -> Box<dyn Fn(&str) -> Reply + Sync> { Box::new(first) };
    let cases = [
        ("fewer records than the total", one_page(|_| ok(page(3, &records(0..2)))), (false, 2, 3)),
        ("more records than the total", one_page(|_| ok(page(1, &records(0..2)))), (false, 2, 1)),
        ("one record is not readable", one_page(|_| ok(page(2, &[record("x", "7.12"), record("CVE-2026-1000", "7.12")]))), (false, 1, 2)),
        // The good records alone fit the total.
        ("one more record, not readable", one_page(|_| ok(page(2, &[records(0..2), vec![record("x", "7.12")]].concat()))), (false, 2, 2)),
        ("one record two times", one_page(|_| ok(page(2, &[records(0..1), records(0..1)].concat()))), (false, 1, 2)),
        ("one more record, two times", one_page(|_| ok(page(2, &[records(0..2), records(0..1)].concat()))), (false, 2, 2)),
        ("a cut page", one_page(|_| ok(page(2, &records(0..2))[..900].to_vec())), (false, 0, 0)),
        ("HTTP 403", one_page(|_| Reply::Is(403, page(2, &records(0..2)))), (false, 0, 0)),
        ("no connection", one_page(|_| Reply::Fail("connection refused")), (false, 0, 0)),
        ("too large", one_page(|_| ok(vec![b' '; MAX_NVD_PAGE_BYTES + 1])), (false, 0, 0)),
        ("no record of a product that has many", one_page(|_| ok(page(0, &[]))), (false, 0, 0)),
        ("the second page fails", two_pages(|_| Reply::Is(503, vec![])), (false, 2000, 2002)),
        ("the second page is the first one", two_pages(|_| ok(page(2002, &records(0..2000)))), (false, 2000, 2002)),
        ("the second page has a larger total", two_pages(|_| ok(page(2003, &records(2000..2003)))), (false, 2003, 2003)),
        ("the second page has a smaller total", two_pages(|_| ok(page(2001, &records(2000..2001)))), (false, 2001, 2002)),
        (
            "more than two pages",
            one_page(|kind| ok(page(4001, &records(if kind == "R1" { 0..2000 } else { 2000..4000 })))),
            (false, 4000, 4001),
        ),
    ];
    for (name, first, want) in cases {
        let net = answers(move |kind| if kind.starts_with("R2") { ok(page(1, &records(0..1))) } else { first(kind) });
        let got = nvd(&net).await;
        assert_eq!(counts(&got.set), [want, (true, 1, 1)], "{name}");
        let (verdict, causes) = verdict(&got.set);
        assert_eq!((verdict, causes.contains(&Cause::DataIncomplete)), (CveVerdict::CannotTell, true), "{name}");
        assert_eq!(got.notes.len(), 1, "{name}: {:?}", got.notes);
        assert!(got.notes[0].starts_with("NVD, CPE query: "), "{name}: {:?}", got.notes);
    }
}

/// NVD can change a record between the two queries. We do not know which of the two is right. A wrong
/// count of the second query does not hide it.
#[tokio::test(start_paused = true)]
async fn the_same_cve_with_two_contents_is_incomplete() {
    let other = || record("CVE-2026-1000", "7.13");
    for (name, second, received) in [("alone", vec![other()], 1), ("with one record too many", [vec![other()], records(1..2)].concat(), 2)]
    {
        let net = answers(|kind| ok(if kind == "R1" { page(1, &records(0..1)) } else { page(1, &second) }));
        let got = nvd(&net).await;
        assert_eq!(counts(&got.set), [(true, 1, 1), (false, received, 1)], "{name}");
        assert_eq!(verdict(&got.set), (CveVerdict::CannotTell, vec![Cause::DataIncomplete]), "{name}");
        assert!(got.notes.iter().any(|note| note.contains("differs")), "{name}: {:?}", got.notes);
    }
}

/// An Archer model can have no CVE in one query. RouterOS and OpenWrt have many, so an empty answer is wrong.
#[tokio::test(start_paused = true)]
async fn an_empty_answer_is_true_only_for_an_archer() {
    let archer = ProductId::Archer(crate::vuln::products::ArcherModel::parse("ax21").unwrap());
    for (product, complete) in [(archer, true), (ProductId::Routeros, false), (ProductId::Openwrt, false)] {
        let net = answers(|kind| if kind == "R1" { ok(page(0, &[])) } else { ok(page(1, &records(0..1))) });
        let got = fetch_nvd(&net, &product, None, deadline_from_now(), now()).await;
        assert_eq!(counts(&got.set), [(complete, 0, 0), (true, 1, 1)], "{product:?}");
        assert_eq!((crate::vuln::verdict::is_complete(&got.set), got.notes.is_empty()), (complete, complete), "{product:?}");
    }
}

/// A found CVE stays found when the other query fails.
#[tokio::test(start_paused = true)]
async fn one_failed_query_hides_no_affected_cve() {
    let affected: Vec<Value> = vec![record("CVE-2026-1000", "7.21")];
    let net = answers(|kind| if kind == "R1" { ok(page(1, &affected)) } else { Reply::Fail("connection refused") });
    let got = nvd(&net).await;
    assert_eq!(verdict(&got.set), (CveVerdict::UpdateSoon, vec![Cause::DataIncomplete]));
}

/// One deadline for all requests: a source that sends one byte each second does not get 40 s for
/// each page, and it does not take the other source with it.
#[tokio::test(start_paused = true)]
async fn a_slow_source_stops_at_the_deadline() {
    for slow in ["R1", "R1+", "R3"] {
        let net = answers(|kind| match kind {
            k if k == slow => Reply::Drip,
            "R1" => ok(page(2001, &records(0..2000))),
            "R1+" => ok(page(2001, &records(2000..2001))),
            "R2" => ok(page(1, &records(0..1))),
            _ => ok(feed(&["CVE-2026-1000"])),
        });
        let deadline = deadline_from_now();
        let (got, kev) = tokio::join!(fetch_nvd(&net, &ProductId::Routeros, None, deadline, now()), fetch_kev(&net, deadline));
        assert_eq!(deadline_from_now(), deadline + DEADLINE, "{slow}: the fetch ends at its deadline");
        let [cpe, keyword] = counts(&got.set);
        assert_eq!((cpe.0, keyword, kev.is_ok()), (slow == "R3", (true, 1, 1), slow != "R3"), "{slow}");
        let green = verdict(&got.set).0 == CveVerdict::NoKnownAffecting;
        assert_eq!(green, slow == "R3", "{slow}");
    }
}

/// The second page starts when the first one arrives. Both have the same deadline.
#[tokio::test(start_paused = true)]
async fn the_deadline_is_not_for_each_page() {
    let net = answers(|kind| if kind.starts_with("R1") { ok(page(2001, &records(0..2000))) } else { Reply::Drip });
    let deadline = deadline_from_now();
    tokio::time::advance(Duration::from_secs(39)).await;
    fetch_nvd(&net, &ProductId::Routeros, None, deadline, now()).await;
    assert_eq!(deadline_from_now(), deadline + DEADLINE, "the fetch ends 1 s after its start");
}

#[tokio::test(start_paused = true)]
async fn the_cisa_list_arrives_whole_or_not_at_all() {
    let deadline = deadline_from_now();
    assert_eq!(fetch_kev(&healthy(vec![]), deadline).await.unwrap().len(), 1);
    let cut = feed(&["CVE-2026-1000"])[..90].to_vec();
    for (name, reply) in
        [("HTTP 500", (500, feed(&["CVE-2026-1000"]))), ("cut", (200, cut)), ("too large", (200, vec![b' '; MAX_KEV_BYTES + 1]))]
    {
        let net = answers(move |_| Reply::Is(reply.0, reply.1.clone()));
        assert!(fetch_kev(&net, deadline).await.is_err_and(|note| note.starts_with("CISA list: ")), "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn more_records_than_the_limit_have_a_note() {
    let net = answers(|kind| match kind {
        "R1" => ok(page(4000, &records(0..2000))),
        "R1+" => ok(page(4000, &records(2000..4000))),
        _ => ok(page(1, &records(4000..4001))),
    });
    let got = nvd(&net).await;
    assert_eq!(counts(&got.set), [(true, 4000, 4000), (true, 1, 1)]);
    assert_eq!(verdict(&got.set), (CveVerdict::CannotTell, vec![Cause::DataIncomplete]));
    assert_eq!(got.notes, ["NVD: more than 4000 records or 50000 parts of them for one product"]);
}
