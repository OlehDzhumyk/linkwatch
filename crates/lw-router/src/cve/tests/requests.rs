//! Which requests leave this host (spec §7.1).

use crate::cve::gather::gather;
use crate::cve::request::{KEV_URL, Query};
use crate::cve::test_util::{Fake, KEY, feed, healthy, kind, ok, page, records};
use crate::vuln::products::{ArcherModel, ProductEvidence, ProductId};
use crate::vuln::test_util::now;
use crate::vuln::types::{Channel, DeviceRef};

const NVD: &str = "https://services.nvd.nist.gov/rest/json/cves/2.0";

fn ax21() -> ProductId {
    ProductId::Archer(ArcherModel::parse("AX21").unwrap())
}

/// The whole list of §7.1. A URL that is not here is a defect.
fn listed(product: &ProductId) -> [String; 4] {
    let (cpe, keyword) = match product {
        ProductId::Routeros => ("cpe%3A2.3%3Ao%3Amikrotik%3Arouteros", "routeros"),
        ProductId::Openwrt => ("cpe%3A2.3%3Ao%3Aopenwrt%3Aopenwrt", "openwrt"),
        ProductId::Archer(_) => ("cpe%3A2.3%3Ao%3Atp-link%3Aarcher_ax21_firmware", "archer%20ax21"),
    };
    let r1 = format!("{NVD}?virtualMatchString={cpe}&noRejected&resultsPerPage=2000");
    let r2 = format!("{NVD}?keywordSearch={keyword}&noRejected&resultsPerPage=2000");
    [format!("{r1}&startIndex=2000"), format!("{r2}&startIndex=2000"), r1, r2]
}

#[test]
fn the_url_builder_gives_only_the_urls_of_the_list() {
    for product in [ProductId::Routeros, ProductId::Openwrt, ax21()] {
        let built = [(Query::Cpe, 1), (Query::Keyword, 1), (Query::Cpe, 0), (Query::Keyword, 0)].map(|(q, page)| q.url(&product, page));
        assert_eq!(built, listed(&product));
    }
}

/// A firmware, a MAC and a `sysName` are in each input that a caller can fill.
#[tokio::test(start_paused = true)]
async fn no_text_of_the_router_reaches_a_request() {
    let texts = [
        "7.15.3 (stable)",
        "02:00:5e:00:53:01",
        "Smith home",
        "AX21 Smith home",
        "ax21&apiKey=1",
        "ax21/../x",
        "AX21 1.1.4 Build 20230219",
    ];
    for text in texts {
        let evidence = ProductEvidence { picked: Some("archer"), model: Some(text), ..ProductEvidence::default() };
        assert!(evidence.product().is_err(), "{text} is not a product, so it sends no request");
        assert!(serde_json::from_value::<ProductId>(serde_json::json!({ "archer": text })).is_err(), "{text}");
        for product in [ProductId::Routeros, ProductId::Openwrt, ax21()] {
            let device = DeviceRef { product: product.clone(), firmware: Some(text.to_string()), channel: Some(Channel::Stable) };
            let net = Fake::new(|url: &str| if kind(url) == "R3" { ok(feed(&["CVE-2020-0001"])) } else { ok(page(2001, &records(0..1))) });
            let dir = tempfile::tempdir().unwrap();
            gather(&net, dir.path(), &device.product, None, now()).await;
            let mut want = [listed(&product).to_vec(), vec![KEV_URL.to_string()]].concat();
            want.sort();
            assert_eq!(net.sent().into_iter().map(|s| s.url).collect::<Vec<_>>(), want);
        }
    }
}

/// The key goes to NVD as a header, never into a URL and never to CISA.
#[tokio::test(start_paused = true)]
async fn the_key_goes_only_to_nvd() {
    for (key, used) in [(Some(KEY), true), (Some(""), false), (None, false), (Some("a key\r\nX-Other: 1"), false)] {
        let net = healthy(records(0..1));
        let dir = tempfile::tempdir().unwrap();
        let got = gather(&net, dir.path(), &ProductId::Routeros, key, now()).await;
        for sent in net.sent() {
            let want = if used && kind(&sent.url) != "R3" { vec![("apiKey".to_string(), KEY.to_string())] } else { vec![] };
            assert_eq!(sent.headers, want, "{key:?}");
            assert!(!sent.url.contains(KEY));
        }
        assert_eq!(got.notes.is_empty(), key != Some("a key\r\nX-Other: 1"), "a key that no header can hold gives a note: {:?}", got.notes);
    }
}
