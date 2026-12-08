//! The `target network` lines of `check` against a data dir in a temp folder. Placeholders only.

use super::*;
use crate::Level;
use chrono::{Duration, Utc};
use lw_model::IfaceRole;
use std::path::PathBuf;

const STORED: &str = "20261208T010203Z";
const MAC_A: &str = "02:00:00:00:00:01";
const MAC_B: &str = "02:00:00:00:00:02";

fn path(iface: &str, role: IfaceRole, ssid: Option<&str>, mac: Option<&str>, gateway: &str) -> PathTarget {
    PathTarget {
        iface: iface.into(),
        role,
        gateway_ip: gateway.parse().ok(),
        gateway_mac: mac.map(Into::into),
        subnet: Some("192.0.2.0/24".into()),
        ssid: ssid.map(Into::into),
    }
}

fn wifi(ssid: &str, mac: Option<&str>) -> PathTarget {
    path("wlo1", IfaceRole::Wifi, Some(ssid), mac, "192.0.2.1")
}

fn wired(mac: Option<&str>, gateway: &str) -> PathTarget {
    path("eth0", IfaceRole::Ethernet, None, mac, gateway)
}

/// A wireless path with no link at the time of the check.
fn down() -> PathTarget {
    PathTarget { iface: "wlo1".into(), role: IfaceRole::Wifi, gateway_ip: None, gateway_mac: None, subnet: None, ssid: None }
}

/// The session on disk before the check.
enum Stored {
    Nothing,
    /// Still open (no summary.json): continues at any age.
    Open(Vec<PathTarget>),
    /// Closed, with the last heartbeat this many hours ago.
    Closed(Vec<PathTarget>, i64),
}

struct DataDir(PathBuf);

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn config_with(stored: Stored) -> (Config, DataDir) {
    let dir = DataDir(std::env::temp_dir().join(format!("lw-target-{}", uuid::Uuid::new_v4())));
    std::fs::create_dir_all(&dir.0).unwrap();
    let cfg = Config { data_dir: dir.0.clone(), ..Config::default() };
    let (targets, closed_hours) = match stored {
        Stored::Nothing => return (cfg, dir),
        Stored::Open(t) => (t, None),
        Stored::Closed(t, h) => (t, Some(h)),
    };
    let started = Utc::now() - Duration::hours(closed_hours.unwrap_or(1) + 1);
    let mut meta = lw_store::synth::meta(STORED, started);
    meta.point = None;
    meta.config = lw_run::config_json(&cfg);
    meta.targets = targets;
    lw_store::synth::SynthSession::create(&dir.0, &meta, started).unwrap().finish().unwrap();
    if let Some(h) = closed_hours {
        let session = dir.0.join(STORED);
        std::fs::write(session.join("summary.json"), "{}").unwrap();
        let beat = (Utc::now() - Duration::hours(h)).to_rfc3339();
        std::fs::write(session.join(lw_store::HEARTBEAT_FILE), format!("{{\"ts\":\"{beat}\"}}")).unwrap();
    }
    (cfg, dir)
}

fn lines(stored: Stored, now: &[PathTarget], vpn: Option<&str>) -> Vec<(Level, String)> {
    let (cfg, _dir) = config_with(stored);
    let found = items(&cfg, now, vpn);
    for i in &found {
        assert_eq!((i.name.as_str(), i.code), ("target network", "target_network"));
        assert_eq!(i.fix.is_some(), i.level == Level::Warn, "a WARN line and only a WARN line has a fix: {}", i.detail);
    }
    found.into_iter().map(|i| (i.level, i.detail)).collect()
}

type Row = (&'static str, Stored, Vec<PathTarget>, Option<&'static str>, Vec<(Level, &'static str)>);

fn rows() -> Vec<Row> {
    use Level::{Info, Ok as Fine, Warn};
    let a = || vec![wired(Some(MAC_A), "192.0.2.1"), wifi("TestNet", Some(MAC_A))];
    let eth_line = (Fine, "eth0: gateway 192.0.2.1, MAC known, subnet 192.0.2.0/24");
    let wifi_line = (Fine, "wlo1: Wi-Fi \"TestNet\", gateway 192.0.2.1, MAC known, subnet 192.0.2.0/24");
    vec![
        (
            "same network",
            Stored::Open(a()),
            a(),
            None,
            vec![eth_line, wifi_line, (Fine, "the next start continues session 20261208T010203Z (same network)")],
        ),
        (
            "another SSID",
            Stored::Open(vec![wifi("TestNet", Some(MAC_A))]),
            vec![wifi("OtherNet", Some(MAC_A))],
            None,
            vec![
                (Fine, "wlo1: Wi-Fi \"OtherNet\""),
                (Warn, "the next start opens a new session: wlo1 is on another network than session 20261208T010203Z (SSID differs)"),
            ],
        ),
        (
            "two gateways",
            Stored::Nothing,
            vec![wifi("TestNet", Some(MAC_B)), wired(Some(MAC_A), "192.0.2.1")],
            None,
            vec![
                wifi_line,
                eth_line,
                (Fine, "no session yet: the first start opens one"),
                (Warn, "wlo1 and eth0 reach different gateways: the paths do not measure one network"),
            ],
        ),
        (
            "MAC not yet known",
            Stored::Open(vec![wifi("TestNet", None)]),
            vec![wifi("TestNet", None), wired(Some(MAC_A), "192.0.2.1")],
            None,
            vec![
                (Info, "wlo1: Wi-Fi \"TestNet\", gateway 192.0.2.1, gateway MAC not yet known"),
                eth_line,
                (Fine, "the next start continues session 20261208T010203Z (same network)"),
            ],
        ),
        (
            "one path down",
            Stored::Open(a()),
            vec![wired(Some(MAC_A), "192.0.2.1"), down()],
            None,
            vec![
                eth_line,
                (Info, "wlo1: no gateway at this moment"),
                (Fine, "the next start continues session 20261208T010203Z (same network)"),
            ],
        ),
        (
            "closed 1 h ago",
            Stored::Closed(a(), 1),
            a(),
            None,
            vec![eth_line, wifi_line, (Fine, "the next start continues session 20261208T010203Z (same network)")],
        ),
        (
            "closed more than 12 h ago",
            Stored::Closed(a(), 13),
            a(),
            None,
            vec![eth_line, wifi_line, (Fine, "the next start opens a new session (it does not continue session 20261208T010203Z")],
        ),
        (
            "VPN has the default route",
            Stored::Nothing,
            vec![wired(Some(MAC_A), "192.0.2.1")],
            Some("tun0"),
            vec![
                eth_line,
                (Fine, "no session yet"),
                (Warn, "the default route of the host goes through tun0 (VPN): probes stay on each path"),
            ],
        ),
    ]
}

#[test]
fn check_names_the_network_and_what_the_next_start_does() {
    for (case, stored, now, vpn, want) in rows() {
        let got = lines(stored, &now, vpn);
        assert_eq!(got.len(), want.len(), "{case}: {got:?}");
        for ((level, detail), (want_level, start)) in got.iter().zip(&want) {
            assert_eq!(level, want_level, "{case}: {detail}");
            assert!(detail.starts_with(start), "{case}: {detail:?} does not start with {start:?}");
        }
    }
}
