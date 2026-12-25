//! B11 of docs/FAILURE-SCENARIOS.md, the run side: both interfaces reach one gateway address, and
//! it answers with two MACs (ARP flux, a repeater, or two routers). The tests run passes of
//! `security_loop`. They give the loop the link state, the gateway MAC and the DHCP server of
//! interfaces that the host does not have.

use super::*;
use crate::config::Config;
use crate::fs_network_facts::{ctx_on, events_so_far};
use crate::hot_add::IfaceList;
use crate::model::{HomeFacts, HomePath, NetworkFingerprint, PathTarget, ScanBss, WifiPassword};
use crate::target_watch::WatchTap;
use crate::target_watch::task::watch_parts;
use std::cell::RefCell;

/// One faked path: the router it is on.
#[derive(Clone, Copy)]
struct Fake {
    name: &'static str,
    gw: Ipv4Addr,
    mac: &'static str,
    dhcp: Option<Ipv4Addr>,
    /// The Wi-Fi that the path is joined to: SSID and access point.
    joined: Option<(&'static str, &'static str)>,
    /// The MAC is from a permanent neighbour entry.
    permanent: bool,
}

thread_local! {
    /// The faked paths of this test thread.
    static PATHS: RefCell<Vec<Fake>> = const { RefCell::new(Vec::new()) };
    /// The scan cache of a faked path that is joined, and how often the loop read it.
    static SCAN_CACHE: RefCell<(Vec<ScanBss>, u32)> = const { RefCell::new((Vec::new(), 0)) };
}

fn fake(name: &str) -> Option<Fake> {
    PATHS.with_borrow(|paths| paths.iter().find(|f| f.name == name).copied())
}

/// The link state that the loop sees: a faked path is up, with its gateway in a /24 subnet.
pub(super) fn link_of(name: &str, real: Option<LinkState>) -> Option<LinkState> {
    let Some(f) = fake(name) else { return real };
    let [a, b, c, _] = f.gw.octets();
    Some(LinkState {
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(Ipv4Addr::new(a, b, c, 10)),
        prefix_len: Some(24),
        gateway: Some(f.gw),
        ..LinkState::default()
    })
}

/// The gateway read that the loop sees: a faked path has its MAC in the ARP table. The ARP reader has no
/// entry for a MAC that names nothing; there the MAC is in the read as it is, as another system can give it.
pub(super) fn gateway_of(name: &str, mut read: GatewayRead) -> GatewayRead {
    let Some(f) = fake(name) else { return read };
    let entry = link::ArpEntry::of(f.gw, f.mac, name, f.permanent);
    if entry.is_none() {
        (read.mac, read.mac_permanent) = (Some(f.mac.into()), f.permanent);
    }
    read.with_entry(entry)
}

/// The DHCP server that the loop sees: the one of the faked path, else the one in the lease files.
pub(super) fn dhcp_of(name: &str, real: Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    fake(name).and_then(|f| f.dhcp).or(real)
}

/// The Wi-Fi station that the loop sees.
pub(super) fn station_of(name: &str, real: Option<WifiStation>) -> Option<WifiStation> {
    let Some(f) = fake(name) else { return real };
    let (ssid, bssid) = f.joined?;
    Some(WifiStation { iface: name.into(), connected: true, ssid: Some(ssid.into()), bssid: Some(bssid.into()), ..Default::default() })
}

/// The scan cache that the loop sees.
pub(super) fn scan_cache_of(name: &str, real: Vec<ScanBss>) -> Vec<ScanBss> {
    if fake(name).is_none() {
        return real;
    }
    SCAN_CACHE.with_borrow_mut(|(cache, reads)| {
        *reads += 1;
        cache.clone()
    })
}

fn on(name: &'static str, mac: &'static str) -> Fake {
    Fake { name, gw: Ipv4Addr::new(192, 0, 2, 1), mac, dhcp: None, joined: None, permanent: false }
}

#[tokio::test]
async fn fs_b11_the_run_reports_one_gateway_with_two_macs_as_a_security_event() {
    let (a, b) = ("02:00:00:00:00:01", "02:00:00:00:00:02");
    // Two paths, two MACs: medium, with the words that a repeater can cause it (task 0498, f4).
    let warning = ("gateway_mac_change".to_string(), "medium".to_string(), Some("lwb11b".to_string()), true, true);
    for (case, mac_of_second, want) in [("two MACs", b, vec![warning]), ("one MAC", a, Vec::new())] {
        PATHS.set(vec![on("lwb11a", a), on("lwb11b", mac_of_second)]);
        let d = tempfile::tempdir().unwrap();
        let (ctx, stop) = ctx_on(d.path(), &["lwb11a", "lwb11b"], Config::default()).await;
        let mut feed = ctx.live.feed.subscribe();
        // Stop is set before the call: the loop makes one pass and returns, with no wait.
        stop.send(true).unwrap();
        security_loop(ctx.clone()).await.unwrap();
        let got: Vec<_> = events_so_far(&ctx, &mut feed)
            .await
            .into_iter()
            .filter_map(|ev| match ev {
                EventKind::Security { detector, severity, iface, detail } => {
                    Some((detector, severity, iface, detail.contains("different MACs across interfaces"), detail.contains("repeater")))
                }
                _ => None,
            })
            .collect();
        assert_eq!(got, want, "{case}");
    }
}

const IFACE: &str = "lwb11n";
const ROUTER_A: Fake = Fake {
    name: IFACE,
    gw: Ipv4Addr::new(192, 0, 2, 1),
    mac: "02:00:00:00:00:0a",
    dhcp: Some(Ipv4Addr::new(192, 0, 2, 1)),
    joined: None,
    permanent: false,
};
/// Router A, and a second DHCP server on its LAN.
const A_NEW_DHCP: Fake = Fake { dhcp: Some(Ipv4Addr::new(192, 0, 2, 99)), ..ROUTER_A };
/// A rogue DHCP server on the LAN of router A that gives its own address as the gateway: another
/// gateway IP and MAC, the same subnet (review 0498 r1 f1).
const ROGUE: Fake = Fake {
    name: IFACE,
    gw: Ipv4Addr::new(192, 0, 2, 99),
    mac: "02:00:00:00:00:0c",
    dhcp: Some(Ipv4Addr::new(192, 0, 2, 99)),
    joined: None,
    permanent: false,
};
const ROUTER_B: Fake = Fake {
    name: IFACE,
    gw: Ipv4Addr::new(198, 51, 100, 1),
    mac: "02:00:00:00:00:0b",
    dhcp: Some(Ipv4Addr::new(198, 51, 100, 1)),
    joined: None,
    permanent: false,
};

/// The events (security and network change) after one pass of `security_loop` per read, with the
/// session target on router `on`, and whether the session split. `write` puts the lease files of a
/// read, by its number, below the root that it gets.
async fn run_passes(on: Fake, reads: &[Fake], write: impl Fn(usize, &Path)) -> (Vec<String>, bool) {
    let (events, split, _) = all_of_passes(on, reads, write).await;
    let events = events.into_iter().filter_map(|ev| match ev {
        EventKind::Security { detector, severity, detail, .. } => Some(format!("{detector} {severity}: {detail}")),
        EventKind::NetworkChange(_) => Some("network_change".into()),
        _ => None,
    });
    (events.collect(), split)
}

/// [`run_passes`] with each event, and the router MAC of the network of the session after the passes.
async fn all_of_passes(on: Fake, reads: &[Fake], write: impl Fn(usize, &Path)) -> (Vec<EventKind>, bool, Option<String>) {
    let d = tempfile::tempdir().unwrap();
    let (mut ctx, _stop) = ctx_on(&d.path().join("data"), &[IFACE], Config::default()).await;
    let [a, b, c, _] = on.gw.octets();
    let start = PathTarget {
        iface: IFACE.into(),
        role: IfaceRole::Ethernet,
        gateway_ip: Some(on.gw.into()),
        gateway_mac: Some(on.mac.into()),
        subnet: Some(format!("{a}.{b}.{c}.0/24")),
        ssid: None,
    };
    let servers = LeaseServers::under(d.path());
    let parts = watch_parts(vec![start], NetworkFingerprint::default(), &WatchTap::default());
    ctx.fingerprint = parts.view.clone();
    let mut feed = ctx.live.feed.subscribe();
    for (n, read) in reads.iter().enumerate() {
        write(n, d.path());
        PATHS.set(vec![*read]);
        security_pass(&ctx, &servers).await;
        parts.task.lock().await.take_queued(&ctx);
    }
    let events = events_so_far(&ctx, &mut feed).await;
    let mac = ctx.fingerprint.fp.lock().unwrap().gateway_mac.clone();
    let mut split = parts.split;
    (events, split.try_recv().is_ok(), mac)
}

/// Task 0648: macOS gives a constant in place of the router MAC until the program has the right to see
/// it. That is no MAC: no alert, no new session, never in the record, and the first real MAC fills it.
#[tokio::test]
async fn a_placeholder_router_mac_is_no_change_and_is_not_stored() {
    const HIDDEN: Fake = Fake { mac: "02:00:00:00:00:00", ..ROUTER_A };
    let real = Some(ROUTER_A.mac);
    let rows = [
        ("the placeholder only", HIDDEN, vec![HIDDEN, HIDDEN, HIDDEN], None),
        ("the placeholder, then the real MAC", HIDDEN, vec![HIDDEN, HIDDEN, ROUTER_A, ROUTER_A], real),
        ("the real MAC, then the placeholder", ROUTER_A, vec![ROUTER_A, HIDDEN, HIDDEN, HIDDEN], real),
        ("the placeholder for some reads", ROUTER_A, vec![ROUTER_A, HIDDEN, HIDDEN, ROUTER_A], real),
    ];
    for (case, on, reads, want) in rows {
        let (events, split, mac) = all_of_passes(on, &reads, |_, _| ()).await;
        assert_eq!((split, mac.as_deref()), (false, want), "{case}");
        for ev in events {
            match ev {
                EventKind::Security { .. } | EventKind::NetworkChange(_) => panic!("{case}: {ev:?}"),
                EventKind::NetworkInfo { fingerprint } => assert_ne!(fingerprint.gateway_mac.as_deref(), Some(HIDDEN.mac), "{case}"),
                _ => {}
            }
        }
    }
}

/// Task 0700 f2: a gateway that answers ARP with a group MAC is one security event. The MAC is never the
/// router: no MAC change, no new session, not in the record. A permanent entry is what a person wrote.
#[tokio::test]
async fn fs_a15_a_group_mac_of_the_gateway_is_an_event_and_no_router() {
    const MULTI: Fake = Fake { mac: "03:bf:00:00:00:01", ..ROUTER_A };
    const BROAD: Fake = Fake { mac: "ff:ff:ff:ff:ff:ff", ..ROUTER_A };
    const WRITTEN: Fake = Fake { permanent: true, ..MULTI };
    const ZERO: Fake = Fake { mac: "00:00:00:00:00:00", ..ROUTER_A };
    let real = Some(ROUTER_A.mac);
    let rows = [
        ("real, group, real", ROUTER_A, vec![ROUTER_A, MULTI, MULTI, ROUTER_A], vec![MULTI.mac], real),
        ("group from the first read", MULTI, vec![MULTI, MULTI, MULTI], vec![MULTI.mac], None),
        ("group from the first read, then real", MULTI, vec![MULTI, MULTI, ROUTER_A, ROUTER_A], vec![MULTI.mac], real),
        ("broadcast", ROUTER_A, vec![ROUTER_A, BROAD, BROAD], vec![BROAD.mac], real),
        ("multicast and broadcast", ROUTER_A, vec![ROUTER_A, MULTI, BROAD, MULTI, BROAD], vec![MULTI.mac, BROAD.mac], real),
        ("permanent", ROUTER_A, vec![ROUTER_A, WRITTEN, WRITTEN], vec![], real),
        ("all zeros", ROUTER_A, vec![ROUTER_A, ZERO, ZERO], vec![], real),
    ];
    for (case, on, reads, want, router) in rows {
        let (events, split, mac) = all_of_passes(on, &reads, |_, _| ()).await;
        assert_eq!((split, mac.as_deref()), (false, router), "{case}");
        let mut seen = Vec::new();
        for ev in events {
            match ev {
                EventKind::Security { detector, severity, detail, .. } => seen.push((detector, severity, detail)),
                EventKind::NetworkChange(_) => panic!("{case}: {ev:?}"),
                EventKind::NetworkInfo { fingerprint } => {
                    assert!([None, real].contains(&fingerprint.gateway_mac.as_deref()), "{case}: {:?}", fingerprint.gateway_mac);
                }
                _ => {}
            }
        }
        assert_eq!(seen.len(), want.len(), "{case}: {seen:?}");
        for ((detector, severity, detail), mac) in seen.iter().zip(want) {
            assert_eq!((detector.as_str(), severity.as_str()), ("gateway_group_mac", "medium"), "{case}");
            assert!(detail.contains(mac), "{case}: {detail}");
        }
    }
    // Home mode: a group MAC is a router that is not known, also in a permanent entry.
    let read = |f: Fake| GatewayRead::default().with_entry(link::ArpEntry::of(f.gw, f.mac, f.name, f.permanent));
    assert_eq!([MULTI, WRITTEN].map(|f| (read(f).mac, read(f).mac_permanent)), [(None, false), (None, false)]);
}

/// Task 0498 (f2): the gateway/DHCP detector reports only a change on the network of the session.
/// A path on another network is a network change: it splits the session and makes no security event.
#[tokio::test]
async fn fs_b11_a_network_change_is_no_rogue_gateway_and_a_new_dhcp_server_is() {
    let dhcp = "rogue_gateway high: DHCP server changed from 192.0.2.1 to 192.0.2.99".to_string();
    let gw = "rogue_gateway high: default gateway changed from 192.0.2.1 to 192.0.2.99".to_string();
    let cases: [(&str, Vec<Fake>, Vec<String>, bool); 4] = [
        ("same network, new DHCP server", vec![ROUTER_A, A_NEW_DHCP], vec![dhcp.clone()], false),
        // The same subnet is the same L2 segment: a new DHCP server there is high, and the split
        // still happens (coordinator decision, review 0498 r1 f1).
        ("same subnet, rogue DHCP that is also the gateway", vec![ROUTER_A, ROGUE, ROGUE], vec![gw, dhcp, "network_change".into()], true),
        ("new network: first read and confirm read", vec![ROUTER_A, ROUTER_B, ROUTER_B], vec!["network_change".into()], true),
        ("another network for one read only", vec![ROUTER_A, ROUTER_B, ROUTER_A], Vec::new(), false),
    ];
    for (case, reads, want, split) in cases {
        assert_eq!(run_passes(ROUTER_A, &reads, |_, _| ()).await, (want, split), "{case}");
    }
}

/// The path and the text of a lease file below the root; no text: the file is gone.
#[cfg(target_os = "linux")]
type LeaseFile = (String, Option<String>);

/// The NetworkManager lease of connection `id`: the address of the host and the DHCP server.
#[cfg(target_os = "linux")]
fn nm(id: u8, iface: &str, own: &str, server: Option<&str>) -> LeaseFile {
    let server = server.map(|s| format!("SERVER_ADDRESS={s}\n")).unwrap_or_default();
    let path = format!("var/lib/NetworkManager/internal-00000000-0000-0000-0000-00000000000{id}-{iface}.lease");
    (path, Some(format!("ADDRESS={own}\n{server}LIFETIME=3600\n")))
}

#[cfg(target_os = "linux")]
fn dhclient(own: &str, server: &str) -> LeaseFile {
    let text = format!(
        "lease {{\n  interface \"{IFACE}\";\n  fixed-address {own};\n  option dhcp-server-identifier {server};\n  expire never;\n}}\n"
    );
    ("var/lib/dhcp/dhclient.leases".into(), Some(text))
}

/// Writes the files of read `n`. Each read has its own file time: the newest file counts.
#[cfg(target_os = "linux")]
fn write_leases(root: &Path, n: usize, files: &[LeaseFile]) {
    for (path, text) in files {
        let full = root.join(path);
        let Some(text) = text else {
            std::fs::remove_file(full).unwrap();
            continue;
        };
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, text).unwrap();
        let at = std::time::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + n as u64);
        std::fs::File::options().write(true).open(&full).and_then(|f| f.set_modified(at)).unwrap();
    }
}

/// Task 0598 (0437 item 10): the server comes from the reader of the `dhcp_lease` events, so a host
/// with NetworkManager or dhclient reports a new DHCP server too. The headline of a changed server
/// is critical: a lease that says nothing about the network of the path must give no change.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn fs_b11_only_a_new_server_in_a_lease_of_the_path_is_a_new_dhcp_server() {
    /// Each pass: the router of the path, and the lease files that are written before it.
    type Passes = Vec<(Fake, Vec<LeaseFile>)>;
    /// The case, the router of the session, the passes, the events, and whether the session split.
    type Row = (&'static str, Fake, Passes, Vec<String>, bool);
    let no_hook = |f| Fake { dhcp: None, ..f };
    let (a, b) = (no_hook(ROUTER_A), no_hook(ROUTER_B));
    let on_a = |server| nm(1, IFACE, "192.0.2.10", server);
    let good = || on_a(Some("192.0.2.1"));
    let on_b = || nm(2, IFACE, "198.51.100.10", Some("198.51.100.1"));
    let gone = |(path, _): LeaseFile| (path, None);
    let broken = |(path, _): LeaseFile| (path, Some("\u{0}\u{1}".to_string()));
    let changed = "rogue_gateway high: DHCP server changed from 192.0.2.1 to 192.0.2.99".to_string();
    let rows: Vec<Row> = vec![
        ("a new server", a, vec![(a, vec![good()]), (a, vec![on_a(Some("192.0.2.99"))])], vec![changed.clone()], false),
        (
            "a new server from another client",
            a,
            vec![(a, vec![good()]), (a, vec![dhclient("192.0.2.10", "192.0.2.99")])],
            vec![changed],
            false,
        ),
        ("the same server from another client", a, vec![(a, vec![good()]), (a, vec![dhclient("192.0.2.10", "192.0.2.1")])], vec![], false),
        (
            "a lease with no server, no file, a broken file, and the lease again",
            a,
            vec![(a, vec![good()]), (a, vec![on_a(None)]), (a, vec![gone(good())]), (a, vec![broken(good())]), (a, vec![good()])],
            vec![],
            false,
        ),
        (
            "the lease of another interface",
            a,
            vec![(a, vec![good()]), (a, vec![nm(2, "lwb11x", "192.0.2.10", Some("192.0.2.99"))])],
            vec![],
            false,
        ),
        (
            "an old lease on the disk at the start",
            a,
            vec![(a, vec![nm(2, IFACE, "192.0.2.77", Some("192.0.2.99"))]), (a, vec![good()])],
            vec![],
            false,
        ),
        ("a move: the old lease stays", a, vec![(a, vec![good()]), (b, vec![]), (b, vec![])], vec!["network_change".into()], true),
        ("the session after a move: first the old lease", b, vec![(b, vec![good()]), (b, vec![]), (b, vec![on_b()])], vec![], false),
        (
            "back after one read of another network: first its lease",
            a,
            vec![(a, vec![good()]), (b, vec![on_b()]), (a, vec![]), (a, vec![good()])],
            vec![],
            false,
        ),
        (
            "back after one read of another network: a lease with no server",
            a,
            vec![(a, vec![good()]), (b, vec![on_b()]), (a, vec![on_a(None)])],
            vec![],
            false,
        ),
        (
            "the session after a move: the old lease, then a new one with no server",
            b,
            vec![(b, vec![good()]), (b, vec![nm(2, IFACE, "198.51.100.10", None)]), (b, vec![on_b()])],
            vec![],
            false,
        ),
    ];
    for (case, on, passes, want, split) in rows {
        let (reads, files): (Vec<Fake>, Vec<Vec<LeaseFile>>) = passes.into_iter().unzip();
        let got = run_passes(on, &reads, |n, root| write_leases(root, n, &files[n])).await;
        assert_eq!(got, (want, split), "{case}");
    }
}

/// Task 0570: one pass gives `Live` all facts of home mode, a later pass replaces them, and the flag
/// of the web layer stays. The serialised snapshot has none of them.
#[tokio::test]
async fn one_pass_writes_the_facts_of_home_mode() {
    const WIFI: Fake = Fake { name: "lwb11w", joined: Some(("TestNet", "02:00:00:00:00:a0")), ..ROUTER_B };
    let d = tempfile::tempdir().unwrap();
    let (mut ctx, stop) = ctx_on(d.path(), &[], Config::default()).await;
    ctx.ifaces = IfaceList::new(vec![(IFACE.into(), IfaceRole::Ethernet), (WIFI.name.into(), IfaceRole::Wifi)]);
    stop.send(true).unwrap();
    assert_eq!(ctx.live.read(|s| s.home.clone()), HomeFacts::default(), "before the first pass nothing is known");

    PATHS.set(vec![ROUTER_A, WIFI]);
    let before = clock::boot_ns();
    security_loop(ctx.clone()).await.unwrap();
    let first = ctx.live.read(|s| s.home.clone());
    let path = |f: Fake, role, ip| HomePath {
        iface: f.name.into(),
        role,
        ip: Some(ip),
        prefix: Some(24),
        gateway_ip: Some(f.gw),
        route_gateway_ip: Some(f.gw),
        gateway_mac: Some(f.mac.into()),
        gateway_permanent: false,
        ssid: f.joined.map(|(ssid, _)| ssid.into()),
        bssid: f.joined.map(|(_, ap)| ap.into()),
        password: WifiPassword::NotKnown,
    };
    let cable = path(ROUTER_A, IfaceRole::Ethernet, Ipv4Addr::new(192, 0, 2, 10));
    let wifi = path(WIFI, IfaceRole::Wifi, Ipv4Addr::new(198, 51, 100, 10));
    // No `assert_eq!` text for the paths: the `Debug` of a path hides its values.
    assert!(first.paths == [cable.clone(), wifi], "every fact of each path");
    let read = first.read_boot_ns.unwrap();
    assert!((before..=clock::boot_ns()).contains(&read), "the time of the boot clock");
    assert!(first.own_addrs == lw_sense::own_addrs::read(), "every address of this host, not only of the paths");
    assert!(!first.everyone_on);
    let shown = serde_json::to_string(&ctx.live.snapshot()).unwrap();
    for private in ["TestNet", WIFI.mac, "02:00:00:00:00:a0"] {
        assert!(!shown.contains(private), "the snapshot has {private}");
    }

    // The Wi-Fi leaves its network: nothing of the last pass stays.
    ctx.live.update(|s| s.home.everyone_on = true);
    PATHS.set(vec![ROUTER_A, Fake { joined: None, ..WIFI }]);
    security_loop(ctx.clone()).await.unwrap();
    let second = ctx.live.read(|s| s.home.clone());
    assert_eq!((second.paths[1].ssid.as_deref(), second.paths[1].bssid.as_deref()), (None, None));
    assert!(second.paths[0] == cable && second.read_boot_ns > Some(read));
    assert!(second.everyone_on, "the pass keeps the flag of the web layer");

    // A permanent neighbour entry is the same on a strange network: the router is not known.
    PATHS.set(vec![Fake { permanent: true, ..ROUTER_A }, WIFI]);
    security_loop(ctx.clone()).await.unwrap();
    let third = ctx.live.read(|s| s.home.clone());
    assert!(third.paths[0] == HomePath { gateway_mac: None, gateway_permanent: true, ..cable }, "only the MAC is not known");
    assert!(third.paths[1].gateway_mac.is_some(), "the other path keeps its MAC");
}

/// Task 0576, E3: the pass reads the scan cache only while "everyone" is on and only of a joined Wi-Fi,
/// and the answer is gone when the next pass does not know it.
#[tokio::test]
async fn the_pass_reads_the_scan_cache_only_while_everyone_is_on() {
    const AP: &str = "02:00:00:00:00:a0";
    const WIFI: Fake = Fake { name: "lwb11s", joined: Some(("TestNet", AP)), ..ROUTER_B };
    const NOT_JOINED: Fake = Fake { joined: None, ..WIFI };
    let d = tempfile::tempdir().unwrap();
    let (mut ctx, stop) = ctx_on(d.path(), &[], Config::default()).await;
    ctx.ifaces = IfaceList::new(vec![(IFACE.into(), IfaceRole::Ethernet), (WIFI.name.into(), IfaceRole::Wifi)]);
    stop.send(true).unwrap();
    let entry = ScanBss { bssid: AP.into(), associated: true, password: WifiPassword::Yes, ..ScanBss::default() };
    let steps = [
        ("the choice is off", false, WIFI, vec![entry.clone()], 0, WifiPassword::NotKnown),
        ("the choice is on", true, WIFI, vec![entry.clone()], 1, WifiPassword::Yes),
        ("the cache is empty", true, WIFI, vec![], 1, WifiPassword::NotKnown),
        ("not joined", true, NOT_JOINED, vec![entry.clone()], 0, WifiPassword::NotKnown),
        ("joined again", true, WIFI, vec![entry.clone()], 1, WifiPassword::Yes),
        ("the choice is off again", false, WIFI, vec![entry], 0, WifiPassword::NotKnown),
    ];
    for (case, everyone_on, wifi, cache, reads, password) in steps {
        ctx.live.update(|s| s.home.everyone_on = everyone_on);
        PATHS.set(vec![ROUTER_A, wifi]);
        SCAN_CACHE.set((cache, 0));
        security_loop(ctx.clone()).await.unwrap();
        let got = ctx.live.read(|s| s.home.paths.iter().map(|p| p.password).collect::<Vec<_>>());
        assert_eq!((SCAN_CACHE.with_borrow(|c| c.1), got), (reads, vec![WifiPassword::NotKnown, password]), "{case}");
    }
}
