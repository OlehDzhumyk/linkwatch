//! The fixed template list. A template reads a message and gives back typed parts only; the parts
//! that name a device are resolved against the monitored interfaces before anything is stored.

use super::limits::MAX_TOKEN;
use crate::model::LogTemplate;

/// The fields of one journal entry that the templates read.
#[derive(Debug, Clone, Copy)]
pub(super) struct Entry<'a> {
    /// `_TRANSPORT=kernel`.
    pub kernel: bool,
    pub message: &'a str,
}

/// What a template found. The tokens are text of the message: never store them as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Hit<'a> {
    pub template: LogTemplate,
    /// A driver name of the message, already checked to be a plain short name.
    pub driver: Option<&'a str>,
    /// An interface name of the message: stored only if it is a monitored one.
    pub iface: Option<&'a str>,
    pub reason_code: Option<u16>,
}

impl<'a> Hit<'a> {
    fn new(template: LogTemplate) -> Self {
        Self { template, driver: None, iface: None, reason_code: None }
    }
}

/// Kernel lines of a Wi-Fi firmware crash, each once per crash: iwlwifi (2 forms), ath10k, ath11k
/// and ath12k, brcmfmac, rtw89, mt76.
const FIRMWARE: [&str; 6] = [
    "Microcode SW error detected",
    "Firmware error detected",
    "firmware crashed",
    "Firmware has halted or crashed",
    "SER catches error",
    "chip reset",
];

/// DHCP client lines of a failed lease: dhclient, NetworkManager (internal client), dhcpcd,
/// systemd-networkd.
const DHCP_FAILED: [&str; 5] =
    ["No DHCPOFFERS received", "request timed out", "state changed timeout", "lease expired", "Could not acquire DHCPv4 lease"];

/// The template of an entry, if one matches.
pub(super) fn classify(e: Entry<'_>) -> Option<Hit<'_>> {
    if e.kernel { kernel(e.message) } else { service(e.message) }
}

fn kernel(m: &str) -> Option<Hit<'_>> {
    if m.starts_with("usb ") {
        if m.contains(": USB disconnect, device number") {
            return Some(Hit::new(LogTemplate::UsbDisconnect));
        }
        if m.contains(": reset ") && m.contains("USB device number") {
            return Some(Hit::new(LogTemplate::UsbReset));
        }
    }
    if m.contains("Out of memory: Killed process") || m.contains("out of memory: Killed process") {
        return Some(Hit::new(LogTemplate::OomKill));
    }
    if let Some(at) = m.find("NETDEV WATCHDOG: ")
        && m.contains("timed out")
    {
        return Some(tx_timeout(m, at));
    }
    FIRMWARE.iter().any(|n| m.contains(n)).then(|| firmware(m))
}

/// A firmware line: the driver, and the first word as an interface (`wlo1: firmware crashed`, a
/// `pr_err` line with no device). The facts take that word only if it names a monitored interface.
fn firmware(m: &str) -> Hit<'_> {
    let iface = m.split_once(": ").map(|(w, _)| w).filter(|w| !w.contains(' '));
    Hit { driver: device_driver(m), iface, ..Hit::new(LogTemplate::FirmwareRestart) }
}

/// `NETDEV WATCHDOG: eth0 (r8169): transmit queue 0 timed out` (before Linux 6.9), or
/// `r8169 0000:03:00.0 eth0: NETDEV WATCHDOG: CPU: 3: transmit queue 0 timed out 5304 ms`.
fn tx_timeout(m: &str, at: usize) -> Hit<'_> {
    let rest = &m[at + "NETDEV WATCHDOG: ".len()..];
    let old = rest.split_once(" (").and_then(|(iface, r)| Some((iface, r.split_once("):")?.0)));
    let (iface, driver) = match old {
        Some((iface, driver)) if !iface.contains(' ') => (Some(iface), plain(driver)),
        _ => (m[..at].trim_end().strip_suffix(':').and_then(|p| p.rsplit(' ').next()), device_driver(m)),
    };
    Hit { iface, driver, ..Hit::new(LogTemplate::TxTimeout) }
}

fn service(m: &str) -> Option<Hit<'_>> {
    if let Some(at) = m.find("CTRL-EVENT-DISCONNECTED") {
        let iface = m[..at].trim_end().strip_suffix(':');
        let reason_code = m[at..].split(' ').find_map(|w| w.strip_prefix("reason=")?.parse().ok());
        return Some(Hit { iface, reason_code, ..Hit::new(LogTemplate::SupplicantDisconnect) });
    }
    if !DHCP_FAILED.iter().any(|n| m.contains(n)) || !(m.contains("dhcp") || m.contains("DHCP") || m.contains("lease")) {
        return None;
    }
    Some(Hit { iface: dhcp_iface(m), ..Hit::new(LogTemplate::DhcpFailure) })
}

/// NetworkManager: `dhcp4 (wlan0): ...`; dhcpcd and networkd: `wlan0: ...`.
fn dhcp_iface(m: &str) -> Option<&str> {
    if let Some((_, r)) = m.split_once("dhcp4 (") {
        return r.split_once(')').map(|(i, _)| i);
    }
    m.split_once(": ").map(|(i, _)| i).filter(|i| !i.contains(' '))
}

/// The driver of a device line: `<driver> <bus id>: ...` (`dev_err`), `<driver> <bus id> <iface>:
/// ...` (`netdev_err`), or `<driver>: ...`. A first word that is an interface name is not a driver.
fn device_driver(m: &str) -> Option<&str> {
    let mut words = m.split(' ');
    let first = words.next()?;
    if let Some(driver) = first.strip_suffix(':') {
        return driver_word(driver);
    }
    words.take(2).any(|w| w.len() > 1 && w.ends_with(':')).then(|| driver_word(first)).flatten()
}

/// Network drivers whose name ends in a digit, as most interface names do (`wlan1`, `eth0`,
/// `wlp2s0`): another word that ends in a digit is an interface (`wlan1: firmware crashed`).
const DIGIT_DRIVERS: [&str; 27] = [
    "adm8211", "aqc111", "ar5523", "atl1", "atl2", "b43", "b44", "bnx2", "carl9170", "e100", "e1000", "ipw2100", "ipw2200", "iwl3945",
    "iwl4965", "mt76", "r8125", "r8126", "r8152", "r8168", "r8169", "rtl8180", "rtl8187", "rtw88", "rtw89", "sky2", "tg3",
];

/// A driver name of a message: [`plain`], and not an interface name (one that ends in a digit and
/// is not in [`DIGIT_DRIVERS`], or the MAC form `wlx`/`enx` and 12 hex digits). The monitored names
/// are checked by the facts.
fn driver_word(s: &str) -> Option<&str> {
    let s = plain(s)?;
    let numbered = s.ends_with(|c: char| c.is_ascii_digit()) && !DIGIT_DRIVERS.contains(&s);
    let mac = s.len() == 15 && (s.starts_with("wlx") || s.starts_with("enx")) && s[3..].bytes().all(|b| b.is_ascii_hexdigit());
    (!numbered && !mac).then_some(s)
}

/// A driver name: short, lower case letters, digits, `_` and `-` only.
pub(super) fn plain(s: &str) -> Option<&str> {
    let ok =
        !s.is_empty() && s.len() <= MAX_TOKEN && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    ok.then_some(s)
}
