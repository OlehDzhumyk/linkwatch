//! The bundle copy of a sample.

use super::*;

/// Task 0486 r3 (r2 f3): the role of the DNS server of a sample uses the one rule of the lease
/// roles: a global address is `dns_public`, an address of a LAN `lan`, every other `reserved`.
#[test]
fn the_dns_server_of_a_sample_has_the_role_of_its_scope() {
    let env = |rec| crate::model::Envelope { v: 1, run: "r".into(), seq: 1, ts: t0(), mono_ns: 0, rec };
    for (server, role) in [
        (GATEWAY, "dns_router"),
        ([192, 168, 77, 53], "lan"),
        ([100, 64, 0, 53], "lan"),
        ([169, 254, 1, 1], "lan"),
        ([9, 9, 9, 9], "dns_public"),
        ([240, 0, 0, 1], "reserved"),
        ([0, 1, 2, 3], "reserved"),
        ([192, 0, 2, 53], "reserved"),
        ([198, 18, 0, 1], "reserved"),
        ([224, 0, 0, 1], "reserved"),
    ] {
        let mut s = sample("wlo1", PathState::Ok, t0());
        s.dns = Some(ProbeResult::ok(9.0).from_server(server.into()));
        let e = env(Record::Sample(s));
        let (_, v) = redact::Redactor::new([&e]).line(&e).unwrap();
        assert_eq!(v["dns"]["server"], role, "{server:?}: {v}");
    }
}

/// Task 0628: a link and byte counts that nobody read stay `null` in the bundle copy. A missing key is
/// not a `v` 1 line, and a 0 is a measured value.
#[test]
fn an_unread_link_and_unread_bytes_stay_null_in_the_bundle_copy() {
    let s = Sample { link: None, rx_delta: None, tx_delta: None, ..sample("wlo1", PathState::Unknown, t0()) };
    let e = crate::model::Envelope { v: 1, run: "r".into(), seq: 1, ts: t0(), mono_ns: 0, rec: Record::Sample(s) };
    let (_, v) = redact::Redactor::new([&e]).line(&e).unwrap();
    for key in ["link", "rx_delta", "tx_delta"] {
        assert_eq!(v.get(key), Some(&serde_json::Value::Null), "{key}: {v}");
    }
}
