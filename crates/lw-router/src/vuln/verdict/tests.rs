use super::*;
use crate::vuln::records::CveRecord;
use crate::vuln::test_util::*;
use crate::vuln::types::{Applicability, Channel, KevInfo, ReasonCode, SourceStatus};
use chrono::TimeDelta;
use std::collections::BTreeMap;

fn affected(id: &str) -> CveRecord {
    with_id(id, nvd(ROUTEROS, &["<7.20"]))
}

fn not_affected(id: &str) -> CveRecord {
    with_id(id, nvd(ROUTEROS, &["<7.10"]))
}

fn unknown(id: &str) -> CveRecord {
    with_id(id, nvd(ROUTEROS, &["=7.10"]))
}

fn bundle(age_days: i64, records: Vec<CveRecord>) -> RecordSet {
    let n = u32::try_from(records.len()).unwrap();
    RecordSet { sources: vec![status(Source::Bundle, age_days, n, n)], ..fetched(&routeros("7.15"), records) }
}

fn failed(source: Source) -> SourceStatus {
    SourceStatus { source, ok: false, as_of: None, received: 0, total: 0 }
}

/// One change of a complete fetch of `records`.
fn fetch_with(records: Vec<CveRecord>, change: impl FnOnce(&mut RecordSet)) -> RecordSet {
    let mut data = fetched(&routeros("7.15"), records);
    change(&mut data);
    data
}

struct Case {
    name: &'static str,
    device: DeviceRef,
    data: RecordSet,
    verdict: CveVerdict,
    causes: &'static [Cause],
}

fn case(name: &'static str, data: RecordSet, verdict: CveVerdict, causes: &'static [Cause]) -> Case {
    Case { name, device: routeros("7.15"), data, verdict, causes }
}

fn check(cases: Vec<Case>) {
    for Case { name, device, data, verdict, causes } in cases {
        let got = assess(&device, &data, now());
        assert_eq!((got.verdict, got.causes.as_slice()), (verdict, causes), "{name}");
        assert!(got.verdict != CveVerdict::NoKnownAffecting || got.counts.unknown == 0, "{name}: green with unknown CVEs");
        assert_eq!(got.limits, LimitCode::ALL, "{name}: the limits are always shown");
    }
}

#[test]
fn each_row_of_the_verdict_table() {
    use CveVerdict::{ActNow, CannotTell, NoKnownAffecting, UpdateSoon};
    let kev = || Some(BTreeMap::from([("CVE-1".to_string(), KevInfo::default())]));
    let in_nvd = |record| CveRecord { kev: Some(KevInfo::default()), ..record };
    let one = || vec![not_affected("CVE-1")];
    check(vec![
        case("V1, the KEV list", fetch_with(vec![affected("CVE-1")], |d| d.kev = kev()), ActNow, &[]),
        case("V1, the NVD record", fetch_with(vec![in_nvd(affected("CVE-1"))], |d| d.kev = None), ActNow, &[]),
        case("V2", fetch_with(vec![affected("CVE-1"), not_affected("CVE-2")], |_| ()), UpdateSoon, &[]),
        case("V2 beside unknown", fetch_with(vec![affected("CVE-1"), unknown("CVE-2")], |_| ()), UpdateSoon, &[Cause::UnknownLeft]),
        // KEV raises a priority. It never makes a CVE apply.
        case("KEV on an unknown CVE", fetch_with(vec![unknown("CVE-1")], |d| d.kev = kev()), CannotTell, &[Cause::UnknownLeft]),
        case("KEV on a fixed CVE", fetch_with(one(), |d| d.kev = kev()), NoKnownAffecting, &[]),
        case("V4", fetch_with(one(), |_| ()), NoKnownAffecting, &[]),
        case("V4 without KEV", fetch_with(one(), |d| d.kev = None), NoKnownAffecting, &[]),
        case(
            "one unknown of three",
            fetch_with([one(), one(), vec![unknown("CVE-3")]].concat(), |_| ()),
            CannotTell,
            &[Cause::UnknownLeft],
        ),
        case("fewer records than the total", fetch_with(one(), |d| d.sources[1].total = 2), CannotTell, &[Cause::DataIncomplete]),
        case(
            "more received than kept",
            fetch_with(one(), |d| (d.sources[0].received, d.sources[0].total) = (2, 2)),
            CannotTell,
            &[Cause::DataIncomplete],
        ),
        case(
            "one query is absent",
            fetch_with(one(), |d| d.sources.retain(|s| s.source != Source::NvdKeyword)),
            CannotTell,
            &[Cause::DataIncomplete],
        ),
        case("nothing checked", fetch_with(vec![], |_| ()), CannotTell, &[Cause::NothingChecked]),
        case(
            "only a rejected record",
            fetch_with(vec![CveRecord { status: "Rejected".into(), ..not_affected("CVE-1") }], |_| ()),
            CannotTell,
            &[Cause::NothingChecked],
        ),
        case("no date", fetch_with(one(), |d| d.sources[0].as_of = None), CannotTell, &[Cause::DataOld]),
        case("30 days", bundle(30, one()), NoKnownAffecting, &[]),
        case("31 days", bundle(31, one()), CannotTell, &[Cause::DataOld]),
        case(
            "one query is old",
            fetch_with(one(), |d| d.sources[1].as_of = Some(now() - TimeDelta::days(31))),
            CannotTell,
            &[Cause::DataOld],
        ),
        case(
            "records of another product",
            fetch_with(one(), |d| d.product = openwrt("").product),
            CannotTell,
            &[Cause::NoData, Cause::NothingChecked],
        ),
        Case {
            device: DeviceRef { firmware: None, ..routeros("") },
            ..case("no firmware", fetch_with(one(), |_| ()), CannotTell, &[Cause::FirmwareUnknown, Cause::UnknownLeft])
        },
        Case {
            device: routeros("7.20.x"),
            ..case("a firmware that does not parse", fetch_with(one(), |_| ()), CannotTell, &[Cause::FirmwareUnparsed, Cause::UnknownLeft])
        },
        Case {
            device: routeros("7.20.x"),
            ..case(
                "the causes have the order of the table",
                bundle(31, one()),
                CannotTell,
                &[Cause::FirmwareUnparsed, Cause::DataOld, Cause::UnknownLeft],
            )
        },
    ]);
    for cause in [Cause::ProductUnsupported, Cause::ProductAmbiguous] {
        let got = no_product(cause, now());
        assert_eq!((got.verdict, got.causes, got.device), (CannotTell, vec![cause], None));
        assert_eq!(got.limits, LimitCode::ALL);
    }
}

#[test]
fn each_hard_case_of_the_data_flow() {
    use CveVerdict::{ActNow, CannotTell, NoKnownAffecting, UpdateSoon};
    let offline =
        |records| fetch_with(records, |d| d.sources = vec![failed(Source::NvdCpe), failed(Source::NvdKeyword), failed(Source::Kev)]);
    let keyword_failed = |records| fetch_with(records, |d| d.sources[1] = failed(Source::NvdKeyword));
    let one = || vec![not_affected("CVE-1")];
    let by_default = CveRecord { kev: Some(KevInfo::default()), ..cna_of(vec![cna_item("MikroTik", "RouterOS", "affected", &["!99.0"])]) };
    let one_channel = with_id("CVE-2", nvd(ROUTEROS, &["<7.10 @-"]));
    check(vec![
        // The table of §4.5 lists each cause that applies; the card shows the first one.
        case(
            "offline, no saved data",
            offline(vec![]),
            CannotTell,
            &[Cause::NoData, Cause::DataIncomplete, Cause::NothingChecked, Cause::DataOld],
        ),
        case("R2 fails, 0 records", keyword_failed(vec![]), CannotTell, &[Cause::DataIncomplete, Cause::NothingChecked]),
        case("offline, a bundle of 5 days", bundle(5, one()), NoKnownAffecting, &[]),
        case("a bundle of 45 days, 2 affected", bundle(45, vec![affected("CVE-1"), affected("CVE-2")]), UpdateSoon, &[Cause::DataOld]),
        case("a bundle of 45 days, 0 affected", bundle(45, one()), CannotTell, &[Cause::DataOld]),
        case("a bundle of the future", bundle(-1, one()), CannotTell, &[Cause::DataOld]),
        Case {
            device: DeviceRef { firmware: None, ..routeros("") },
            ..case(
                "no firmware, KEV and affected by default",
                fetch_with(vec![by_default.clone()], |_| ()),
                CannotTell,
                &[Cause::FirmwareUnknown, Cause::UnknownLeft],
            )
        },
        case("the same with a firmware", fetch_with(vec![by_default], |_| ()), ActNow, &[]),
        case("no channel, a range for one channel", fetch_with(vec![one_channel.clone()], |_| ()), CannotTell, &[Cause::UnknownLeft]),
        case("no channel, ranges for each channel", fetch_with(one(), |_| ()), NoKnownAffecting, &[]),
        Case {
            device: DeviceRef { channel: Some(Channel::Stable), ..routeros("7.15") },
            ..case("the owner picks the channel", fetch_with(vec![one_channel], |_| ()), NoKnownAffecting, &[])
        },
        case("NVD is too slow, a part arrived", fetch_with(one(), |d| d.sources[0].ok = false), CannotTell, &[Cause::DataIncomplete]),
        case("R2 fails, 1 affected", keyword_failed(vec![affected("CVE-1")]), UpdateSoon, &[Cause::DataIncomplete]),
        case("R2 fails, 0 affected", keyword_failed(one()), CannotTell, &[Cause::DataIncomplete]),
    ]);
    let kev_failed = fetch_with(vec![affected("CVE-1")], |d| {
        d.kev = None;
        d.sources[2] = failed(Source::Kev);
    });
    let got = assess(&routeros("7.15"), &kev_failed, now());
    assert_eq!((got.verdict, got.kev_checked), (CveVerdict::UpdateSoon, false));
    assert!(assess(&routeros("7.15"), &fetch_with(one(), |_| ()), now()).kev_checked);
}

/// The counts stop a green result also when no cause is listed.
#[test]
fn a_complete_check_has_records_and_no_unknown() {
    let counts = |not_affected, unknown| CveCounts { not_affected, unknown, ..CveCounts::default() };
    assert_eq!(verdict(counts(1, 0), &[]), CveVerdict::NoKnownAffecting);
    assert_eq!(verdict(counts(1, 1), &[]), CveVerdict::CannotTell);
    assert_eq!(verdict(counts(0, 0), &[]), CveVerdict::CannotTell);
    assert_eq!(verdict(counts(1, 0), &[Cause::DataOld]), CveVerdict::CannotTell);
}

#[test]
fn a_saved_assessment_gets_old() {
    let device = routeros("7.15");
    let day = |days| now() + TimeDelta::days(days);
    let green = assess(&device, &fetched(&device, vec![not_affected("CVE-1")]), now());
    assert_eq!(green.clone().read_at(day(30)).verdict, CveVerdict::NoKnownAffecting);
    let old = green.clone().read_at(day(31));
    assert_eq!((old.verdict, old.causes.clone()), (CveVerdict::CannotTell, vec![Cause::DataOld]));
    assert_eq!(old.assessed_at, now());
    // A clock that went back and then forward.
    assert_eq!(green.clone().read_at(day(-1)).read_at(day(1)), green);
    let found = assess(&device, &fetched(&device, vec![affected("CVE-1"), unknown("CVE-2")]), now()).read_at(day(31));
    assert_eq!((found.verdict, found.causes), (CveVerdict::UpdateSoon, vec![Cause::DataOld, Cause::UnknownLeft]));
    let absent = no_product(Cause::ProductUnsupported, now());
    assert_eq!(absent.clone().read_at(day(31)), absent);
}

#[test]
fn the_list_has_the_most_urgent_cve_first() {
    let score = |record: CveRecord, nvd: Option<f32>, cna: Option<f32>| CveRecord { cvss_nvd_primary: nvd, cvss_cna: cna, ..record };
    let kev = |record: CveRecord| CveRecord { kev: Some(KevInfo::default()), ..record };
    let data = fetched(
        &routeros("7.15"),
        vec![
            not_affected("CVE-7"),
            unknown("CVE-6"),
            kev(unknown("CVE-5")),
            score(affected("CVE-4"), None, None),
            // The NVD score decides, not the higher one of the CNA (E5).
            score(affected("CVE-3"), Some(7.2), Some(9.8)),
            score(affected("CVE-2"), None, Some(9.1)),
            score(kev(affected("CVE-1")), Some(5.0), None),
        ],
    );
    let got = assess(&routeros("7.15"), &data, now());
    let ids: Vec<&str> = got.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["CVE-1", "CVE-2", "CVE-3", "CVE-4", "CVE-5", "CVE-6", "CVE-7"]);
    let scores: Vec<_> = got.items[1..4].iter().map(|i| (i.cvss, i.cvss_source)).collect();
    assert_eq!(scores, [(Some(9.1), Some(CvssSource::Cna)), (Some(7.2), Some(CvssSource::NvdPrimary)), (None, None)]);
    assert_eq!(got.counts, CveCounts { affected: 4, affected_kev: 1, not_affected: 1, unknown: 2 });
    assert_eq!((got.items[1].applies, got.items[1].reason), (Applicability::Affected, ReasonCode::InRange));
    assert_eq!(got.items[1].evidence, ["NVD: <7.20"]);
}

/// More records than we check are never a complete answer. A found CVE stays found.
#[test]
fn a_product_above_the_record_limit_is_incomplete() {
    let many =
        |count: usize, record: fn(&str) -> CveRecord| -> Vec<CveRecord> { (0..count).map(|n| record(&format!("CVE-{n}"))).collect() };
    let above = || many(MAX_RECORDS + 1, not_affected);
    // The record, its configuration and the node are 3 parts.
    let of_parts = |parts: usize| vec![nvd(ROUTEROS, &vec!["<7.10"; parts - 3])];
    check(vec![
        case("at the limit", fetch_with(many(MAX_RECORDS, not_affected), |_| ()), CveVerdict::NoKnownAffecting, &[]),
        case("above the limit", fetch_with(above(), |_| ()), CveVerdict::CannotTell, &[Cause::DataIncomplete]),
        case("a bundle above the limit", bundle(0, above()), CveVerdict::CannotTell, &[Cause::DataIncomplete]),
        case("at the limit of parts", bundle(0, of_parts(MAX_PARTS)), CveVerdict::NoKnownAffecting, &[]),
        case("above the limit of parts", bundle(0, of_parts(MAX_PARTS + 1)), CveVerdict::CannotTell, &[Cause::DataIncomplete]),
        case(
            "above the limit, 1 affected",
            fetch_with([above(), vec![affected("CVE-1")]].concat(), |_| ()),
            CveVerdict::UpdateSoon,
            &[Cause::DataIncomplete],
        ),
    ]);
}
