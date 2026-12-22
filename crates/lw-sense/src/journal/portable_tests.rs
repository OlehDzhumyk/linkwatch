//! The tests of the journal reader that need no fake sysfs and no file mode: they run on each system.

use super::reader::Reader;
use super::template::{Entry, Hit, classify};
use crate::model::LogTemplate;
use std::time::Duration;

/// One row: the transport, the device, the message, and the hit.
fn hit(template: LogTemplate, driver: Option<&'static str>, iface: Option<&'static str>, reason_code: Option<u16>) -> Option<Hit<'static>> {
    Some(Hit { template, driver, iface, reason_code })
}

#[test]
fn the_templates_give_typed_parts_only() {
    use LogTemplate as T;
    let rows: [(bool, &str, Option<Hit<'static>>); 19] = [
        (true, "iwlwifi 0000:00:14.3: Microcode SW error detected. Restarting 0x0.", hit(T::FirmwareRestart, Some("iwlwifi"), None, None)),
        (
            true,
            "brcmfmac: brcmf_fw_crashed: Firmware has halted or crashed",
            hit(T::FirmwareRestart, Some("brcmfmac"), Some("brcmfmac"), None),
        ),
        (true, "mt7921e 0000:01:00.0: chip reset", hit(T::FirmwareRestart, Some("mt7921e"), None, None)),
        (true, "mt76: chip reset", hit(T::FirmwareRestart, Some("mt76"), Some("mt76"), None)),
        // A driver whose name ends in a digit (0474 r2 f5).
        (true, "sky2 0000:03:00.0: firmware crashed", hit(T::FirmwareRestart, Some("sky2"), None, None)),
        // An interface name is not a driver (0423 r1 f4); the first word can be an interface
        // (0474 r2 f3): the facts store it only if it is a monitored one.
        (true, "wlan1: firmware crashed", hit(T::FirmwareRestart, None, Some("wlan1"), None)),
        (true, "wlx02000000000a: firmware crashed", hit(T::FirmwareRestart, None, Some("wlx02000000000a"), None)),
        // The MAC form of a WWAN name is an interface too (`lw_model::mac_form_prefix`, task 0486 r2).
        (true, "wwx02000000000a: firmware crashed", hit(T::FirmwareRestart, None, Some("wwx02000000000a"), None)),
        (true, "usb 1-2: USB disconnect, device number 5", hit(T::UsbDisconnect, None, None, None)),
        (true, "usb 1-2: reset high-speed USB device number 5 using xhci_hcd", hit(T::UsbReset, None, None, None)),
        (true, "NETDEV WATCHDOG: eth0 (r8169): transmit queue 0 timed out", hit(T::TxTimeout, Some("r8169"), Some("eth0"), None)),
        (
            true,
            "r8169 0000:03:00.0 eth0: NETDEV WATCHDOG: CPU: 3: transmit queue 0 timed out 5304 ms",
            hit(T::TxTimeout, Some("r8169"), Some("eth0"), None),
        ),
        (true, "Out of memory: Killed process 4242 (someapp) total-vm:1000kB", hit(T::OomKill, None, None, None)),
        (true, "oom-kill:constraint=CONSTRAINT_NONE,task=someapp,pid=4242", None),
        (
            false,
            "wlan0: CTRL-EVENT-DISCONNECTED bssid=02:00:00:00:00:01 reason=4 locally_generated=1",
            hit(T::SupplicantDisconnect, None, Some("wlan0"), Some(4)),
        ),
        (false, "<warn>  [1800000000.1234] dhcp4 (wlan0): request timed out", hit(T::DhcpFailure, None, Some("wlan0"), None)),
        (false, "No DHCPOFFERS received.", hit(T::DhcpFailure, None, None, None)),
        (false, "<info>  [1800000000.1234] device (wlan0): state change: activated -> deactivating", None),
        (true, "usb 1-2: new high-speed USB device number 6 using xhci_hcd", None),
    ];
    for (kernel, message, want) in rows {
        assert_eq!(classify(Entry { kernel, message }), want, "{message}");
    }
}

#[test]
fn a_journal_path_in_a_log_line_is_its_file_name() {
    use super::paths::short;
    let id = "0123456789abcdef0123456789abcdef";
    let rows = [
        (format!("permission denied: /var/log/journal/{id}/system.journal"), "permission denied: system.journal"),
        (format!("open \"/run/log/journal/{id}/user-1000.journal\" failed"), "open \"user-1000.journal\" failed"),
        ("no journal in /var/log/journal".to_string(), "no journal in (journal dir)"),
        ("corrupt entry".to_string(), "corrupt entry"),
    ];
    for (text, want) in rows {
        assert_eq!(short(&text), want);
    }
}

#[test]
fn a_journal_that_cannot_be_read_says_why() {
    use super::reader::not_seen;
    use crate::model::LogNotSeen;
    let dir = tempfile::tempdir().unwrap();
    let missing = [dir.path().join("no-journal-here")];
    let Err(e) = Reader::open_dirs(&missing, dir.path(), &[], Duration::from_millis(20)) else { panic!("opened a missing directory") };
    assert_eq!(e.why, LogNotSeen::Missing);
    let denied = sdjournal::SdJournalError::PermissionDenied { path: dir.path().join("system.journal") };
    assert_eq!(not_seen(&denied), LogNotSeen::Permission);
    let io = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    assert_eq!(not_seen(&sdjournal::SdJournalError::Io { op: "open", path: None, source: io }), LogNotSeen::Permission);
}
