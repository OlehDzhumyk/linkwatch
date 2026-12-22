//! A stored router MAC that names no router is missing (task 0648): the sessions of two homes with it
//! are not the same network, and a real MAC of a later event fills it.

use super::*;
use lw_core::compare::{CompareOpts, NetworkMatch, compare};

/// The constant that macOS gives in place of the router MAC.
const HIDDEN: &str = "02:00:00:00:00:00";
const REAL: &str = "02:11:22:33:44:55";
const OTHER: &str = "00:00:5e:00:53:01";

/// A session whose `meta.json` has the router MAC `stored`, with one event for each of `later`.
fn session(stored: &str, later: &[&str]) -> SessionResult {
    let d = tempfile::tempdir().unwrap();
    let mut events = vec![suspend(1)];
    events.extend(
        later
            .iter()
            .zip(2..)
            .map(|(mac, seq)| line(seq, seq as u32, &format!(r#""kind":"network_info","fingerprint":{{"gateway_mac":"{mac}"}}"#))),
    );
    write_session(d.path(), &events);
    let network = format!(r#""network":{{"gateway_mac":"{stored}"}},"config""#);
    std::fs::write(d.path().join("meta.json"), META.replace(r#""config""#, &network)).unwrap();
    load(d.path(), &LoadOpts::default()).unwrap()
}

#[test]
fn a_stored_placeholder_mac_never_makes_two_homes_one_network() {
    use NetworkMatch::{Different, Same, Unknown};
    let rows = [
        ("two homes with the placeholder", session(HIDDEN, &[]), session(HIDDEN, &[]), Unknown),
        ("the placeholder and a real MAC", session(HIDDEN, &[]), session(REAL, &[]), Unknown),
        ("the first real MAC of an event fills the placeholder", session(HIDDEN, &[HIDDEN, REAL]), session(REAL, &[HIDDEN]), Same),
        ("filled with another router", session(HIDDEN, &[OTHER]), session(REAL, &[]), Different),
        ("control: one real local MAC", session(REAL, &[]), session(REAL, &[]), Same),
        ("control: two real MACs", session(REAL, &[]), session(OTHER, &[]), Different),
    ];
    for (case, a, b, want) in rows {
        for s in [&a, &b] {
            assert_ne!(s.network.gateway_mac.as_deref(), Some(HIDDEN), "{case}: the result shows it as a router");
        }
        let got = compare(vec![a, b], &CompareOpts::default());
        assert_eq!(got.network_matches[0].match_kind, want, "{case}: {}", got.network_matches[0].reason);
    }
}
