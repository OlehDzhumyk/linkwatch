//! Task 0486 (ADR 0018 D5 MAC row): the index keeps the stored name of a path, the bundle lines
//! show its alias. The layer per path joins both under the alias.

use super::path_layers;
use crate::model::{EvidenceBundle, PathState};

const BUNDLE: &str = include_str!("../../../../testdata/compat/evidence/bundle-v1.json");
const MAC_NAME: &str = "wlx00c0ca123456";

/// The pinned bundle with its path renamed: the samples get `samples`, the aggregates `aggregates`.
fn renamed(samples: &str, aggregates: &str) -> EvidenceBundle {
    let mut b: EvidenceBundle = serde_json::from_str(BUNDLE).unwrap();
    b.samples.iter_mut().for_each(|v| v["iface"] = samples.into());
    b.aggregates.iter_mut().for_each(|a| a.iface = aggregates.into());
    b
}

#[test]
fn a_mac_form_path_is_one_layer_under_its_alias() {
    let rows = [
        ("lines and aggregates by the alias", renamed("wifi-usb", "wifi-usb")),
        ("aggregates by the stored name (a bundle written before task 0486 r2)", renamed("wifi-usb", MAC_NAME)),
    ];
    for (case, b) in rows {
        let got: Vec<(String, Option<PathState>)> =
            path_layers(&b, &[MAC_NAME.to_owned()]).into_iter().map(|l| (l.iface, l.state)).collect();
        assert_eq!(got, vec![("wifi-usb".to_owned(), Some(PathState::LanDown))], "{case}");
    }
}
