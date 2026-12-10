//! The texts of the Wi-Fi checks (`preflight_wifi.rs`): English and Ukrainian side by side.

texts! {
    WIFI_NAME: "wifi {iface}" => "Wi-Fi-інтерфейс {iface}";
    WIFI_OK: "ssid {ssid}, {freq} MHz, signal {signal} dBm" => "SSID {ssid}, {freq} МГц, сигнал {signal} дБм";
    WIFI_ERR_FIX: "Wi-Fi statistics will be missing" => "статистики Wi-Fi не буде";
    POWER_SAVE_NAME: "wifi power_save {iface}" => "енергозбереження Wi-Fi {iface}";
    POWER_SAVE_DETAIL: "power_save is ON (adds RTT jitter)" => "power_save УВІМКНЕНО (додає джитер RTT)";
    POWER_SAVE_FIX: "sudo iw dev {iface} set power_save off (or set NetworkManager wifi.powersave = 2)"
        => "sudo iw dev {iface} set power_save off (або задайте в NetworkManager wifi.powersave = 2)";
    NOT_JOINED_DETAIL: "path not connected: the OS has joined no Wi-Fi network on it, so only the other paths are measured"
        => "шлях не підключено: ОС не приєднала його до жодної мережі Wi-Fi, тому вимірюються лише інші шляхи";
    NOT_JOINED_FIX: "join a network at OS level: `sudo nmcli device wifi connect \"<network>\" --ask` (nmcli asks for the password), or in netplan `wifis: { {iface}: { dhcp4: true, access-points: { \"<network>\": { password: \"<password>\" } } } }`; linkwatch measures the path when it has a link"
        => "приєднайтеся до мережі на рівні ОС: `sudo nmcli device wifi connect \"<network>\" --ask` (nmcli попросить пароль) або в netplan `wifis: { {iface}: { dhcp4: true, access-points: { \"<network>\": { password: \"<password>\" } } } }`; linkwatch вимірює шлях, щойно в нього з'являється зв'язок";
    COUNTRY_NAME: "wifi country {iface}" => "країна Wi-Fi {iface}";
    COUNTRY_WORLD: "00 (world domain: lower TX power, some 5 GHz channels passive)" => "00 (світовий домен: нижча потужність TX, деякі канали 5 ГГц пасивні)";
    COUNTRY_FIX: "set your country code: `sudo iw reg set <CC>` (e.g. GB; persist with cfg80211 ieee80211_regdom=<CC> or the wpa_supplicant country= setting)"
        => "задайте код своєї країни: `sudo iw reg set <CC>` (наприклад, GB; щоб зберегти його, використайте cfg80211 ieee80211_regdom=<CC> або параметр country= у wpa_supplicant)";
    SCAN_NAME: "wifi scan {iface}" => "сканування Wi-Fi {iface}";
    SCAN_IN_SERVICE: "not tried while the service measures; `linkwatch check` tries a scan"
        => "не пробуємо, поки служба вимірює; `linkwatch check` пробує сканування";
    SCAN_ALLOWED: "allowed" => "дозволено";
    SCAN_FIX: "needs CAP_NET_ADMIN (the systemd service has it); without it only cached scan results are used"
        => "потрібна CAP_NET_ADMIN (служба systemd її має); без неї використовуються лише кешовані результати сканування";
}
