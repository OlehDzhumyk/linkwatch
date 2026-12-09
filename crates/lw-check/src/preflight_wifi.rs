//! Wi-Fi checks of `check` via nl80211: association, power save, country, scan permission.

use crate::{Item, Level, item};
use lw_model::{IfaceRole, WifiStation};
use lw_sense::wifi;

/// What the Wi-Fi checks ask the radio. A test gives its own radio.
trait Radio {
    fn station(&mut self, iface: &str) -> Result<WifiStation, String>;
    fn country(&mut self, iface: &str) -> Option<String>;
    /// Starts an active scan: the radio leaves its channel for a moment.
    fn scan(&mut self, iface: &str) -> Result<(), String>;
}

impl Radio for wifi::Nl80211 {
    fn station(&mut self, iface: &str) -> Result<WifiStation, String> {
        wifi::Nl80211::station(self, iface).map_err(|e| format!("{e:#}"))
    }

    fn country(&mut self, iface: &str) -> Option<String> {
        self.reg_alpha2(iface).ok().flatten()
    }

    fn scan(&mut self, iface: &str) -> Result<(), String> {
        self.trigger_scan(iface).map_err(|e| format!("{e:#}"))
    }
}

fn open() -> Result<Box<dyn Radio>, String> {
    #[cfg(test)]
    if let Ok(fake) = FAKE_RADIO.try_with(Clone::clone) {
        return Ok(Box::new(fake));
    }
    Ok(Box::new(wifi::Nl80211::open().map_err(|e| format!("{e:#}"))?))
}

#[cfg(test)]
tokio::task_local! {
    /// The radio of a test, for the checks that run inside its scope.
    pub(crate) static FAKE_RADIO: FakeRadio;
}

/// A radio on a 5 GHz network that counts the scans that it was asked for. `.1`: the radio is
/// joined to no network (task 0434).
#[cfg(test)]
#[derive(Clone, Default)]
pub(crate) struct FakeRadio(std::sync::Arc<std::sync::atomic::AtomicUsize>, bool);

#[cfg(test)]
impl FakeRadio {
    /// A radio that the OS has not joined to a network.
    pub(crate) fn not_joined() -> Self {
        Self(Default::default(), true)
    }

    pub(crate) fn scans(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(test)]
impl Radio for FakeRadio {
    fn station(&mut self, _: &str) -> Result<WifiStation, String> {
        if self.1 {
            return Ok(WifiStation::default());
        }
        Ok(WifiStation { connected: true, freq_mhz: Some(5180), ..Default::default() })
    }

    fn country(&mut self, _: &str) -> Option<String> {
        None
    }

    fn scan(&mut self, _: &str) -> Result<(), String> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
}

/// Checks each Wi-Fi interface. Returns whether one is associated on 2.4 GHz.
pub(crate) fn wifi_checks(ifaces: &[(String, IfaceRole)], out: &mut Vec<Item>) -> bool {
    let mut wifi_on_24ghz = false;
    for (name, _) in ifaces.iter().filter(|(_, r)| *r == IfaceRole::Wifi) {
        match open().and_then(|mut radio| radio.station(name).map(|s| (s, radio))) {
            Ok((st, mut radio)) if !st.connected => {
                out.push(not_connected(name));
                country_and_scan(name, radio.as_mut(), out);
            }
            Ok((st, mut radio)) => {
                wifi_on_24ghz |= st.freq_mhz.is_some_and(|f| f < 3000);
                out.push(item(
                    Level::Ok,
                    format!("wifi {name}"),
                    format!("ssid {:?}, {:?} MHz, signal {:?} dBm", st.ssid, st.freq_mhz, st.signal_dbm),
                    None,
                ));
                if st.power_save == Some(true) {
                    out.push(
                        item(
                            Level::Warn,
                            format!("wifi power_save {name}"),
                            "power_save is ON (adds RTT jitter)",
                            Some(&format!("sudo iw dev {name} set power_save off (or set NetworkManager wifi.powersave = 2)")),
                        )
                        .code("wifi_power_save"),
                    );
                }
                country_and_scan(name, radio.as_mut(), out);
            }
            Err(e) => out.push(item(Level::Warn, format!("wifi {name}"), e, Some("Wi-Fi statistics will be missing"))),
        }
    }
    wifi_on_24ghz
}

/// A Wi-Fi interface that the OS has joined to no network (task 0434). linkwatch never joins a
/// network and never handles a Wi-Fi password: the fix is the OS step, with placeholders only.
fn not_connected(name: &str) -> Item {
    let fix = format!(
        "join a network at OS level: `sudo nmcli device wifi connect \"<network>\" --ask` (nmcli asks for the password), \
         or in netplan `wifis: {{ {name}: {{ dhcp4: true, access-points: {{ \"<network>\": {{ password: \"<password>\" }} }} }} }}`; \
         linkwatch measures the path when it has a link"
    );
    let detail = "path not connected: the OS has joined no Wi-Fi network on it, so only the other paths are measured";
    item(Level::Warn, format!("wifi {name}"), detail, Some(&fix)).code("wifi_not_connected")
}

fn country_and_scan(name: &str, radio: &mut dyn Radio, out: &mut Vec<Item>) {
    // H18: the world domain "00" limits TX power and forbids active use of some 5 GHz channels.
    if let Some(cc) = radio.country(name) {
        let world = cc == "00";
        out.push(item(
            if world { Level::Warn } else { Level::Ok },
            format!("wifi country {name}"),
            if world { "00 (world domain: lower TX power, some 5 GHz channels passive)".to_string() } else { cc },
            world.then_some("set your country code: `sudo iw reg set <CC>` (e.g. GB; persist with cfg80211 ieee80211_regdom=<CC> or the wpa_supplicant country= setting)"),
        ));
    }
    out.push(scan_item(name, radio));
}

/// Whether a scan is allowed: only a try can tell. The service never tries one (spec §2.1).
fn scan_item(name: &str, radio: &mut dyn Radio) -> Item {
    if crate::start::in_service() {
        let why = "not tried while the service measures; `linkwatch check` tries a scan";
        return item(Level::Info, format!("wifi scan {name}"), why, None);
    }
    let scan = radio.scan(name);
    item(
        if scan.is_ok() { Level::Ok } else { Level::Warn },
        format!("wifi scan {name}"),
        match &scan {
            Ok(()) => "allowed".into(),
            Err(e) => e.clone(),
        },
        scan.is_err().then_some("needs CAP_NET_ADMIN (the systemd service has it); without it only cached scan results are used"),
    )
}
