//! The state table of `lease.rs`, one row per case, on files in a temporary directory.

use super::*;
use crate::model::{DhcpLeaseEvent, EventKind, HostRole, LeaseField, LeaseHost, LeaseInfo, LeaseNotSeen, LeaseSource};
use std::fs::{File, OpenOptions};
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

const UUID: &str = "00000000-0000-0000-0000-000000000000";
const NETWORKD: &str = "run/systemd/netif/leases/3";

fn time(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000 + secs)
}

/// A lease file with a host name and a domain, which must not reach a stored line.
fn lease(server: &str) -> String {
    format!(
        "# This is private data. Do not parse.\nADDRESS=10.0.0.50\nROUTER=10.0.0.1\nSERVER_ADDRESS={server}\n\
         T1=12h\nT2=21h\nLIFETIME=1d\nDNS=10.0.0.1 9.9.9.9\nHOSTNAME=secret-host\nDOMAINNAME=secret.example\n"
    )
}

struct Host {
    root: PathBuf,
    watch: LeaseWatch,
}

impl Host {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("lw-sense-lease-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let watch = LeaseWatch::new(LeaseDirs::under(&root));
        Self { root, watch }
    }

    /// Writes `text` to `path` with the modification time `at` seconds.
    fn write(&self, path: &str, text: &str, at: u64) {
        let full = self.root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, text).unwrap();
        OpenOptions::new().write(true).open(&full).and_then(|f: File| f.set_modified(time(at))).unwrap();
    }

    fn remove(&self, path: &str) {
        std::fs::remove_file(self.root.join(path)).unwrap();
    }

    fn check_at(&mut self, now: u64) -> Option<EventKind> {
        let iface = LeaseIface { name: "wlan0", ifindex: Some(3), ipv4: None, gateway: None };
        self.watch.check(&iface, time(now))
    }

    fn check(&mut self) -> Option<EventKind> {
        self.check_at(100)
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn changed(ev: Option<EventKind>) -> Vec<LeaseField> {
    let Some(EventKind::DhcpLease(DhcpLeaseEvent { lease: Some(_), changed, not_seen: None, .. })) = ev else { panic!("a lease: {ev:?}") };
    changed
}

fn not_seen(ev: Option<EventKind>) -> LeaseNotSeen {
    let Some(EventKind::DhcpLease(DhcpLeaseEvent { lease: None, not_seen: Some(why), .. })) = ev else { panic!("not seen: {ev:?}") };
    why
}

/// The role of a server in a LAN: no address.
fn role(role: HostRole) -> LeaseHost {
    LeaseHost { role, addr: None }
}

/// The lease of [`lease`] as it is stored.
fn stored(source: LeaseSource, server: HostRole) -> LeaseInfo {
    let public = LeaseHost { role: HostRole::Public, addr: Some([9, 9, 9, 9].into()) };
    LeaseInfo {
        source,
        server: Some(role(server)),
        dns: vec![role(HostRole::Gateway), public],
        start: None,
        lease_s: Some(86_400),
        renew_s: Some(43_200),
        rebind_s: Some(75_600),
    }
}

fn nm() -> String {
    format!("var/lib/NetworkManager/internal-{UUID}-wlan0.lease")
}

#[test]
fn a_rewritten_network_manager_lease_with_a_new_server_is_one_change_event() {
    let mut host = Host::new();
    host.write(&nm(), &lease("10.0.0.1"), 0);
    let first = host.check();
    let want = EventKind::DhcpLease(DhcpLeaseEvent {
        iface: "wlan0".into(),
        lease: Some(stored(LeaseSource::NetworkManager, HostRole::Gateway).started(Some(time(0)))),
        changed: vec![],
        prev_server: None,
        not_seen: None,
    });
    assert_eq!(first, Some(want));
    assert_eq!(host.check(), None, "no change");
    host.write(&nm(), &lease("10.0.0.2"), 10);
    let second = host.check();
    let want = EventKind::DhcpLease(DhcpLeaseEvent {
        iface: "wlan0".into(),
        lease: Some(stored(LeaseSource::NetworkManager, HostRole::Lan).started(Some(time(10)))),
        changed: vec![LeaseField::Server],
        prev_server: Some(role(HostRole::Gateway)),
        not_seen: None,
    });
    assert_eq!(second, Some(want));
    // Every value that the stored line gets is in the event (its field names: the compat list).
    let all = format!("{second:?}");
    assert!(!all.contains("secret") && !all.contains("10.0.0."), "no host name, domain or LAN address: {all}");
    assert_eq!(host.check(), None, "one event");
}

#[test]
fn a_half_written_file_is_read_again() {
    let mut host = Host::new();
    host.write(NETWORKD, &lease("10.0.0.1"), 0);
    assert!(changed(host.check()).is_empty());
    for (cut, at) in [("", 10), ("# This is private data. Do not parse.\nADDRESS=10.0.0.50\nSERVER_ADD", 11)] {
        host.write(NETWORKD, cut, at);
        assert_eq!(host.check(), None, "{cut:?}");
    }
    host.write(NETWORKD, &lease("10.0.0.2"), 12);
    assert_eq!(changed(host.check()), [LeaseField::Server]);
    host.write(NETWORKD, "", 20);
    assert_eq!((host.check(), host.check()), (None, None));
    assert_eq!(not_seen(host.check()), LeaseNotSeen::Unreadable, "the third check");
    assert_eq!(host.check(), None);
}

#[test]
fn a_renewal_or_a_new_time_of_the_file_is_no_change() {
    let mut host = Host::new();
    host.write(NETWORKD, &lease("10.0.0.1"), 0);
    assert!(changed(host.check()).is_empty());
    host.write(NETWORKD, &lease("10.0.0.1"), 10);
    assert_eq!(host.check(), None, "same content, new time");
    host.write(NETWORKD, &lease("10.0.0.1").replace("T1=12h", "T1=11h"), 20);
    assert_eq!(host.check(), None, "a renewal with the same server");
    host.write(NETWORKD, &lease("10.0.0.1").replace("9.9.9.9", "149.112.112.112"), 30);
    assert_eq!(changed(host.check()), [LeaseField::Dns]);
    host.write(NETWORKD, &lease("10.0.0.1").replace("9.9.9.9", "149.112.112.112").replace("10.0.0.50", "10.0.0.51"), 40);
    assert_eq!(changed(host.check()), [LeaseField::Address]);
}

const DHCLIENT: &str = "var/lib/dhcp/dhclient.leases";

/// A dhclient block: it states the expiry, so the start of the lease is `expire` minus one day.
fn block(expire: u64) -> String {
    format!(
        "lease {{\n  interface \"wlan0\";\n  fixed-address 10.0.0.50;\n  option dhcp-lease-time 86400;\n  \
         option dhcp-server-identifier 10.0.0.1;\n  expire epoch {expire};\n}}\n"
    )
}

#[test]
fn a_renewal_that_states_a_new_start_is_no_change() {
    let mut host = Host::new();
    host.write(DHCLIENT, &block(1_800_086_400), 0);
    assert!(changed(host.check()).is_empty());
    host.write(DHCLIENT, &(block(1_800_086_400) + &block(1_800_090_000)), 20);
    assert_eq!(host.check(), None);
}

#[test]
fn the_newest_file_of_the_monitored_interface_counts() {
    let mut host = Host::new();
    host.write(&nm().replace("wlan0", "eth0"), &lease("10.0.0.9"), 90);
    host.write("var/lib/dhcpcd/eth0.lease", "not a reply", 91);
    assert_eq!(not_seen(host.check()), LeaseNotSeen::NoFile, "the files of other interfaces");

    host.write(NETWORKD, &lease("10.0.0.1"), 20);
    host.write(&nm(), "# This is private data. Do not parse.\nADDRESS=10.0.0.50\n", 10);
    let ev = host.check();
    let Some(EventKind::DhcpLease(DhcpLeaseEvent { lease: Some(l), .. })) = &ev else { panic!("a lease: {ev:?}") };
    assert_eq!(l.source, LeaseSource::Networkd);
    // The other client writes later: it holds the lease now. It states the address only, so the
    // server is unknown, not changed.
    host.write(&nm(), "# This is private data. Do not parse.\nADDRESS=10.0.0.50\n", 30);
    assert_eq!(host.check(), None);
}

#[test]
fn a_removed_file_is_unknown_and_a_return_is_compared_with_the_last_lease() {
    let mut host = Host::new();
    host.write(NETWORKD, &lease("10.0.0.1"), 0);
    assert!(changed(host.check()).is_empty());
    host.remove(NETWORKD);
    assert_eq!(not_seen(host.check()), LeaseNotSeen::NoFile);
    assert_eq!(host.check(), None, "said once");
    host.write(NETWORKD, &lease("10.0.0.2"), 10);
    assert_eq!(changed(host.check()), [LeaseField::Server]);
}

#[test]
fn a_lease_past_its_time_is_not_the_current_one() {
    let mut host = Host::new();
    host.write(DHCLIENT, &block(1_800_086_400), 0);
    assert!(changed(host.check_at(86_400)).is_empty(), "at its end");
    assert_eq!(not_seen(host.check_at(86_401)), LeaseNotSeen::Expired);
    host.write(DHCLIENT, &block(1_800_172_802), 86_402);
    assert!(changed(host.check_at(86_403)).is_empty(), "seen again, as before");
}

/// The time of the file is a guess for the start: a client may renew and not write the file.
#[test]
fn a_file_that_states_no_start_does_not_expire() {
    let mut host = Host::new();
    host.write(NETWORKD, &lease("10.0.0.1"), 0);
    assert!(changed(host.check_at(86_401)).is_empty());
}

/// Task 0486: only a global address (`Ipv4Scope`) is `public` and keeps its address. A LAN range
/// is `lan`, every other range `reserved` (r2: a broken or hostile server does not look like a
/// LAN resolver); neither stores the address.
#[test]
fn only_a_global_server_keeps_its_address() {
    let mut f = Facts::empty(LeaseSource::Networkd);
    (f.address, f.router) = (Some([10, 0, 0, 50].into()), Some([10, 0, 0, 1].into()));
    let iface = LeaseIface { name: "wlan0", ifindex: Some(3), ipv4: None, gateway: None };
    let rows: [([u8; 4], HostRole); 13] = [
        ([9, 9, 9, 9], HostRole::Public),
        ([10, 0, 0, 1], HostRole::Gateway),
        ([10, 0, 0, 50], HostRole::Own),
        ([127, 0, 0, 53], HostRole::Own),
        ([10, 0, 0, 2], HostRole::Lan),
        ([100, 64, 0, 1], HostRole::Lan),
        ([169, 254, 0, 9], HostRole::Lan),
        ([192, 0, 2, 53], HostRole::Reserved),
        ([198, 18, 0, 1], HostRole::Reserved),
        ([0, 1, 2, 3], HostRole::Reserved),
        ([224, 0, 0, 251], HostRole::Reserved),
        ([240, 0, 0, 1], HostRole::Reserved),
        ([255, 255, 255, 255], HostRole::Reserved),
    ];
    for (a, role) in rows {
        let got = host(a.into(), &f, &iface);
        let want = LeaseHost { role, addr: (role == HostRole::Public).then_some(a.into()) };
        assert_eq!(got, want, "{a:?}");
    }
}
