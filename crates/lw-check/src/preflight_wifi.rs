//! Wi-Fi checks of `check` via nl80211: association, power save, country, scan permission.

use crate::text::report::VALUE;
use crate::text::wifi as t;
use crate::{Level, Line, item};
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
        match self.start_scan(iface) {
            // A scan of another program runs: the radio can scan.
            Err(e) if !wifi::scan_runs_already(&e) => Err(format!("{e:#}")),
            _ => Ok(()),
        }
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
pub(crate) fn wifi_checks(ifaces: &[(String, IfaceRole)], out: &mut Vec<Line>) -> bool {
    let mut wifi_on_24ghz = false;
    for (name, _) in ifaces.iter().filter(|(_, r)| *r == IfaceRole::Wifi) {
        match open().and_then(|mut radio| radio.station(name).map(|s| (s, radio))) {
            Ok((st, mut radio)) if !st.connected => {
                out.push(not_connected(name));
                country_and_scan(name, radio.as_mut(), out);
            }
            Ok((st, mut radio)) => {
                wifi_on_24ghz |= st.freq_mhz.is_some_and(|f| f < 3000);
                let detail = t::WIFI_OK
                    .arg("ssid", format!("{:?}", st.ssid))
                    .arg("freq", format!("{:?}", st.freq_mhz))
                    .arg("signal", format!("{:?}", st.signal_dbm));
                out.push(item(Level::Ok, t::WIFI_NAME.arg("iface", name), detail, None));
                if st.power_save == Some(true) {
                    let fix = t::POWER_SAVE_FIX.arg("iface", name);
                    let line = item(Level::Warn, t::POWER_SAVE_NAME.arg("iface", name), t::POWER_SAVE_DETAIL.p(), Some(fix));
                    out.push(line.code("wifi_power_save"));
                }
                country_and_scan(name, radio.as_mut(), out);
            }
            Err(e) => out.push(item(Level::Warn, t::WIFI_NAME.arg("iface", name), VALUE.arg("v", e), Some(t::WIFI_ERR_FIX.p()))),
        }
    }
    wifi_on_24ghz
}

/// A Wi-Fi interface that the OS has joined to no network (task 0434). linkwatch never joins a
/// network and never handles a Wi-Fi password: the fix is the OS step, with placeholders only.
fn not_connected(name: &str) -> Line {
    let fix = t::NOT_JOINED_FIX.arg("iface", name);
    item(Level::Warn, t::WIFI_NAME.arg("iface", name), t::NOT_JOINED_DETAIL.p(), Some(fix)).code("wifi_not_connected")
}

fn country_and_scan(name: &str, radio: &mut dyn Radio, out: &mut Vec<Line>) {
    // H18: the world domain "00" limits TX power and forbids active use of some 5 GHz channels.
    if let Some(cc) = radio.country(name) {
        let world = cc == "00";
        let detail = if world { t::COUNTRY_WORLD.p() } else { VALUE.arg("v", cc) };
        let level = if world { Level::Warn } else { Level::Ok };
        out.push(item(level, t::COUNTRY_NAME.arg("iface", name), detail, world.then(|| t::COUNTRY_FIX.p())));
    }
    out.push(scan_item(name, radio));
}

/// Whether a scan is allowed: only a try can tell. The service never tries one (spec §2.1).
fn scan_item(name: &str, radio: &mut dyn Radio) -> Line {
    if crate::start::in_service() {
        return item(Level::Info, t::SCAN_NAME.arg("iface", name), t::SCAN_IN_SERVICE.p(), None);
    }
    let scan = radio.scan(name);
    let detail = match &scan {
        Ok(()) => t::SCAN_ALLOWED.p(),
        Err(e) => VALUE.arg("v", e),
    };
    let level = if scan.is_ok() { Level::Ok } else { Level::Warn };
    item(level, t::SCAN_NAME.arg("iface", name), detail, scan.is_err().then(|| t::SCAN_FIX.p()))
}
