//! The texts of the host checks (`host.rs`): English and Ukrainian side by side.

texts! {
    RP_FILTER_NAME: "rp_filter {iface}" => same;
    RP_FILTER_DETAIL: "effective {eff} (all={all}, {iface}={dev})" => "діє {eff} (all={all}, {iface}={dev})";
    RP_FILTER_FIX: "strict mode drops replies on the second interface; set net.ipv4.conf.all.rp_filter=2 and the per-interface value to 0 or 2"
        => "суворий режим відкидає відповіді на другому інтерфейсі; задайте net.ipv4.conf.all.rp_filter=2, а для кожного інтерфейсу значення 0 або 2";

    CABLE_NAME: "cable {iface}" => "кабель {iface}";
    CABLE_DETAIL: "{speed} Mbit/s, {duplex} duplex" => "{speed} Мбіт/с, дуплекс {duplex}";
    CABLE_DETAIL_FULL: "{speed} Mbit/s, full duplex" => "{speed} Мбіт/с, повний дуплекс";
    CABLE_DETAIL_HALF: "{speed} Mbit/s, half duplex" => "{speed} Мбіт/с, напівдуплекс";
    CABLE_HALF_FIX: "half duplex means a bad cable or port; replace the patch cable or try another router port"
        => "напівдуплекс означає поганий кабель або порт; замініть патч-корд або спробуйте інший порт роутера";
    CABLE_SLOW_FIX: "100 Mbit/s on a gigabit NIC usually means a damaged cable pair; ignore if the router port is 100 Mbit/s"
        => "100 Мбіт/с на гігабітній мережевій карті зазвичай означає пошкоджену пару в кабелі; не зважайте, якщо порт роутера має 100 Мбіт/с";

    NIC_ERRORS_NAME: "nic errors {iface}" => "помилки NIC {iface}";
    NIC_ERRORS_DETAIL: "rx_crc_errors={crc} rx_frame_errors={frame} carrier_changes={changes} (since boot){note}"
        => "rx_crc_errors={crc} rx_frame_errors={frame} carrier_changes={changes} (від завантаження){note}";
    /// Task 0633.
    COUNT_NOT_READ: "not read" => "не прочитано";
    NIC_ERRORS_ZERO: "; 0 does not prove that the cable is good: some network cards do not count these errors"
        => "; 0 не доводить, що кабель справний: деякі мережеві карти не рахують цих помилок";
    NIC_ERRORS_FIX: "CRC/frame errors point to the cable, the jack or the NIC; replace the cable before a long run"
        => "помилки CRC і кадрів вказують на кабель, роз'єм або мережеву карту; замініть кабель перед довгим заміром";

    BUS_POWER_NAME: "bus power {iface}" => "живлення шини {iface}";
    BUS_POWER_DETAIL: "{bus} power/control={value}{aspm}" => same;
    BUS_POWER_ASPM: ", aspm {policy}" => same;
    BUS_POWER_USB_FIX: "USB autosuspend can drop carrier for seconds: echo on > /sys/class/net/<if>/device/../power/control, or boot with usbcore.autosuspend=-1"
        => "автопризупинення USB може обривати зв'язок на кілька секунд: echo on > /sys/class/net/<if>/device/../power/control, або завантажте систему з usbcore.autosuspend=-1";
    BUS_POWER_PCI_FIX: "PCIe runtime PM adds wake-up jitter: echo on > /sys/class/net/<if>/device/power/control (and consider pcie_aspm=off)"
        => "керування живленням PCIe під час роботи додає затримки пробудження: echo on > /sys/class/net/<if>/device/power/control (і розгляньте pcie_aspm=off)";

    MAC_NAME: "mac {iface}" => "MAC-адреса {iface}";
    MAC_DETAIL: "random MAC address (addr_assign_type=1)" => "випадкова MAC-адреса (addr_assign_type=1)";
    MAC_WIFI_FIX: "a changing MAC resets DHCP/ARP on the router and splits device counts; set NetworkManager wifi.cloned-mac-address=permanent for this network"
        => "змінна MAC-адреса скидає DHCP/ARP на роутері й роздвоює облік пристроїв; задайте в NetworkManager wifi.cloned-mac-address=permanent для цієї мережі";
    MAC_WIRED_FIX: "a changing MAC resets DHCP/ARP on the router; set ethernet.cloned-mac-address=permanent"
        => "змінна MAC-адреса скидає DHCP/ARP на роутері; задайте ethernet.cloned-mac-address=permanent";

    MTU_NAME: "mtu {iface}" => "MTU інтерфейсу {iface}";
    MTU_DETAIL: "{mtu} (< 1500)" => same;
    MTU_FIX: "small probes pass but large TCP/DNS packets may be dropped; check PPPoE/VPN settings or set MTU 1500"
        => "малі запити проходять, але великі пакети TCP/DNS можуть губитися; перевірте налаштування PPPoE/VPN або задайте MTU 1500";

    TETHER_NAME: "tethering {iface}" => "USB-модем {iface}";
    TETHER_DETAIL: "USB tethering ({driver}), not measured" => "роздавання інтернету через USB ({driver}), не вимірюється";
    TETHER_FIX: "to measure it, add [[interfaces]] name = \"{iface}\" to the config"
        => "щоб вимірювати його, додайте до конфігурації [[interfaces]] name = \"{iface}\"";

    ROUTES_NAME: "default routes" => "маршрути за замовчуванням";
    ROUTES_DETAIL: "metrics {list}{primary}" => "метрики {list}{primary}";
    ROUTES_PRIMARY: "; primary {iface} is not monitored" => "; основний {iface} не відстежується";
    ROUTES_FIX: "give each default route its own metric (e.g. Ethernet 100, Wi-Fi 600) so the host's own traffic does not jump between paths"
        => "дайте кожному маршруту за замовчуванням власну метрику (наприклад, Ethernet 100, Wi-Fi 600), щоб власний трафік хоста не перескакував між шляхами";

    DNS_NAME: "dns resolver" => "DNS-резолвер";
    DNS_SERVERS: "{n} server(s) in resolv.conf" => "серверів у resolv.conf: {n}";
    DNS_STUB: "local stub (systemd-resolved); probes use its upstream servers"
        => "локальна заглушка (systemd-resolved); запити йдуть на її зовнішні сервери";
    DNS_CONFIGURED: "local resolver; probes use [targets] dns_servers" => "локальний резолвер; запити йдуть на [targets] dns_servers";
    DNS_LOCAL_ONLY: "only a local resolver (dnsmasq/AdGuard/Pi-hole/dnscrypt?) and no upstream list"
        => "лише локальний резолвер (dnsmasq/AdGuard/Pi-hole/dnscrypt?) і немає списку зовнішніх серверів";
    DNS_FIX: "DNS probes are skipped or test only the local cache; set [targets] dns_servers to the router or ISP resolvers"
        => "DNS-запити пропускаються або перевіряють лише локальний кеш; задайте в [targets] dns_servers резолвери роутера або провайдера";

    VPN_NAME: "vpn / tunnels" => "VPN / тунелі";
    VPN_NONE: "none active" => "активних немає";
    VPN_ACTIVE: "active: {list}" => "активні: {list}";
    VPN_FIX: "a VPN can carry the internet probes instead of the monitored interface; stop it during the run or check `ip route get 1.1.1.1`"
        => "VPN може переносити інтернет-запити замість інтерфейсу, що відстежується; вимкніть його на час заміру або перевірте `ip route get 1.1.1.1`";

    CONNTRACK_NAME: "conntrack" => same;
    CONNTRACK_DETAIL: "{count}/{max} ({pct}%){bridges}" => same;
    CONNTRACK_BRIDGES: "; container bridges: {list}{veth}" => "; мости контейнерів: {list}{veth}";
    CONNTRACK_VETH: " +{n} veth" => same;
    CONNTRACK_FIX: "the host firewall table is almost full and drops new connections; raise net.netfilter.nf_conntrack_max or stop the busy service"
        => "таблиця мережевого екрана хоста майже повна й відкидає нові з'єднання; збільште net.netfilter.nf_conntrack_max або зупиніть навантажену службу";

    MANAGERS_NAME: "network managers" => "менеджери мережі";
    MANAGERS_NONE: "none detected" => "не виявлено";
    MANAGERS_FIX: "two managers can re-apply routes or renew DHCP at random; make sure each interface is managed by only one of them"
        => "два менеджери можуть у довільний момент знову застосувати маршрути або оновити DHCP; переконайтеся, що кожним інтерфейсом керує лише один із них";

    RFKILL_NAME: "rfkill wlan" => same;
    RFKILL_DETAIL: "blocked: {list}" => "заблоковано: {list}";
    RFKILL_HARD: "{radio} (hard)" => "{radio} (апаратно)";
    RFKILL_FIX: "rfkill unblock wifi (a hard block is a physical switch or BIOS setting)"
        => "rfkill unblock wifi (апаратне блокування — це фізичний перемикач або налаштування BIOS)";

    BLUETOOTH_NAME: "bluetooth" => "радіо Bluetooth";
    BLUETOOTH_24: "radio on while Wi-Fi uses 2.4 GHz" => "радіо ввімкнене, а Wi-Fi працює на 2,4 ГГц";
    BLUETOOTH_OTHER: "radio on (Wi-Fi is not on 2.4 GHz)" => "радіо ввімкнене (Wi-Fi не на 2,4 ГГц)";
    BLUETOOTH_FIX: "combo Wi-Fi+BT cards share the 2.4 GHz antenna and add 50-150 ms RTT spikes; run `rfkill block bluetooth` during the test"
        => "комбіновані карти Wi-Fi+BT ділять антену 2,4 ГГц і додають сплески RTT на 50-150 мс; виконайте `rfkill block bluetooth` на час тесту";
}
