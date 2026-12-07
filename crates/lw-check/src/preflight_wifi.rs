//! Wi-Fi checks of `check` via nl80211: association, power save, country, scan permission.

use crate::{Item, Level, item};
use lw_model::IfaceRole;
use lw_sense::wifi;

/// Checks each Wi-Fi interface. Returns whether one is associated on 2.4 GHz.
pub(crate) fn wifi_checks(ifaces: &[(String, IfaceRole)], out: &mut Vec<Item>) -> bool {
    let mut wifi_on_24ghz = false;
    for (name, _) in ifaces.iter().filter(|(_, r)| *r == IfaceRole::Wifi) {
        match wifi::Nl80211::open().and_then(|mut nl| nl.station(name).map(|s| (s, nl))) {
            Ok((st, mut nl)) => {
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
                country_and_scan(name, &mut nl, out);
            }
            Err(e) => out.push(item(Level::Warn, format!("wifi {name}"), format!("{e:#}"), Some("Wi-Fi statistics will be missing"))),
        }
    }
    wifi_on_24ghz
}

fn country_and_scan(name: &str, nl: &mut wifi::Nl80211, out: &mut Vec<Item>) {
    // H18: the world domain "00" limits TX power and forbids active use of some 5 GHz channels.
    if let Ok(Some(cc)) = nl.reg_alpha2(name) {
        let world = cc == "00";
        out.push(item(
            if world { Level::Warn } else { Level::Ok },
            format!("wifi country {name}"),
            if world { "00 (world domain: lower TX power, some 5 GHz channels passive)".to_string() } else { cc },
            world.then_some("set your country code: `sudo iw reg set <CC>` (e.g. GB; persist with cfg80211 ieee80211_regdom=<CC> or the wpa_supplicant country= setting)"),
        ));
    }
    let scan = nl.trigger_scan(name);
    out.push(item(
        if scan.is_ok() { Level::Ok } else { Level::Warn },
        format!("wifi scan {name}"),
        match &scan {
            Ok(()) => "allowed".into(),
            Err(e) => format!("{e:#}"),
        },
        scan.is_err().then_some("needs CAP_NET_ADMIN (the systemd service has it); without it only cached scan results are used"),
    ));
}
