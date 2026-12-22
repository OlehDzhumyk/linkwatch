use super::*;

fn archer(model: &str) -> ProductId {
    ProductId::Archer(ArcherModel::parse(model).unwrap())
}

#[test]
fn only_a_checked_archer_model_parses() {
    for (text, want) in [
        ("AX21", "ax21"),
        ("Archer AX21", "ax21"),
        ("TP-Link Archer C7", "c7"),
        ("archer be9300", "be9300"),
        ("A6", "a6"),
        ("c50v", "c50v"),
    ] {
        assert_eq!(ArcherModel::parse(text).as_ref().map(ArcherModel::as_str), Some(want), "{text}");
    }
    let refused = [
        "",
        "archer",
        "ax",
        "archer smith-home",
        "smith-home",
        "archer c7 smith",
        "Archer AX21 v3",
        "ax21&x=1",
        "ax21/../a",
        "ax12345",
        "ax21ab",
        "x21",
        "deco m5",
        "ax２1",
        "tp-link",
        "c7\nhost",
    ];
    for text in refused {
        assert_eq!(ArcherModel::parse(text), None, "{text:?}");
    }
}

/// The saved files hold a product id. A model that the pattern refuses must not come back through them.
#[test]
fn a_saved_product_holds_no_free_text() {
    use serde::de::IntoDeserializer;
    use serde::de::value::{Error, StringDeserializer};
    let read = |text: &str| {
        let text: StringDeserializer<Error> = text.to_string().into_deserializer();
        ArcherModel::deserialize(text)
    };
    assert_eq!(read("ax21").unwrap().as_str(), "ax21");
    assert!(read("smith-home").is_err());
}

#[test]
fn the_request_texts_come_from_the_table() {
    let cases = [
        (ProductId::Routeros, "cpe:2.3:o:mikrotik:routeros", "routeros"),
        (ProductId::Openwrt, "cpe:2.3:o:openwrt:openwrt", "openwrt"),
        (archer("TP-Link Archer AX21"), "cpe:2.3:o:tp-link:archer_ax21_firmware", "archer ax21"),
    ];
    for (product, cpe, keyword) in cases {
        assert_eq!((product.cpe_match().as_str(), product.keyword().as_str()), (cpe, keyword));
    }
}

#[test]
fn a_login_or_a_pick_proves_the_product_and_a_text_does_not() {
    use Cause::{ProductAmbiguous, ProductUnsupported};
    let none = ProductEvidence::default();
    let cases = [
        ("no evidence", none, Err(ProductAmbiguous)),
        (
            "the brand does not decide",
            ProductEvidence { model: Some("TP-Link Archer C7"), openwrt_login: true, ..none },
            Ok(ProductId::Openwrt),
        ),
        ("MikroTik login", ProductEvidence { mikrotik_login: true, ..none }, Ok(ProductId::Routeros)),
        (
            "both logins",
            ProductEvidence { mikrotik_login: true, openwrt_login: true, model: Some("Example R7000"), ..none },
            Err(ProductAmbiguous),
        ),
        (
            "both logins and a pick",
            ProductEvidence { mikrotik_login: true, openwrt_login: true, picked: Some("openwrt"), ..none },
            Ok(ProductId::Openwrt),
        ),
        (
            "a pick against a login",
            ProductEvidence { mikrotik_login: true, picked: Some("archer"), model: Some("C7"), ..none },
            Err(ProductAmbiguous),
        ),
        ("RouterOS or SwOS", ProductEvidence { model: Some("MikroTik CRS326"), ..none }, Err(ProductAmbiguous)),
        ("a pick without a row", ProductEvidence { model: Some("MikroTik CRS326"), picked: Some("swos"), ..none }, Err(ProductUnsupported)),
        ("two rows match", ProductEvidence { model: Some("Archer C7 OpenWrt"), ..none }, Err(ProductAmbiguous)),
        ("no row matches", ProductEvidence { model: Some("Example R7000"), ..none }, Err(ProductUnsupported)),
        ("a part of a word is no match", ProductEvidence { model: Some("Searcher 5"), ..none }, Err(ProductUnsupported)),
        ("a pick without its model", ProductEvidence { picked: Some("archer"), ..none }, Err(ProductAmbiguous)),
        ("a private name", ProductEvidence { picked: Some("archer"), model: Some("archer smith-home"), ..none }, Err(ProductUnsupported)),
        ("a picked Archer", ProductEvidence { picked: Some("archer"), model: Some("Archer AX21"), ..none }, Ok(archer("ax21"))),
    ];
    for (name, evidence, want) in cases {
        assert_eq!(evidence.product(), want, "{name}");
    }
}
