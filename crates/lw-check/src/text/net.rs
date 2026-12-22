//! The texts of the network checks (`lib.rs`, `preflight_net.rs`, `deep.rs`, `preflight_router.rs`,
//! `preflight_target.rs`): English and Ukrainian side by side.

texts! {
    IFACES_NAME: "interfaces" => "інтерфейси";
    IFACES_NONE: "no network interface to monitor yet" => "поки немає мережевого інтерфейсу, який можна відстежувати";
    IFACES_FIX: "plug in a cable or a network adapter, or join a Wi-Fi network at OS level (`sudo nmcli device wifi connect \"<network>\" --ask`): in auto mode the service adds it when it appears, with no restart"
        => "під'єднайте кабель або мережевий адаптер, або приєднайтеся до мережі Wi-Fi на рівні ОС (`sudo nmcli device wifi connect \"<network>\" --ask`): в автоматичному режимі служба додасть його, щойно він з'явиться, без перезапуску";
    IFACES_UNREAD: "the network interfaces of this system cannot be read, so none is measured"
        => "не вдається прочитати мережеві інтерфейси цієї системи, тому жоден не вимірюється";
    IFACES_UNREAD_FIX: "make /sys/class/net readable for the service; in auto mode the run reads it again and adds each interface, with no restart"
        => "надайте службі доступ на читання до /sys/class/net; в автоматичному режимі вона прочитає його знову й додасть кожен інтерфейс без перезапуску";
    NOT_YET: "this build cannot measure on this system yet"
        => "ця збірка поки не вміє вимірювати в цій системі";
    IFACES_NO_ROLE: "no interface has a known role (Wi-Fi or Ethernet), so none is measured"
        => "система не повідомляє роль (Wi-Fi чи Ethernet) жодного інтерфейсу, тому жоден не вимірюється";
    IFACES_NO_ROLE_FIX: "set the `role` of each interface under [[interfaces]] in the config"
        => "задайте `role` кожного інтерфейсу в [[interfaces]] у конфігурації";
    IFACE_NO_ROLE_NAME: "iface {iface}" => "інтерфейс {iface}";
    IFACE_NO_ROLE: "this system does not say if it is Wi-Fi or Ethernet, so it is not measured"
        => "система не повідомляє, чи це Wi-Fi, чи Ethernet, тому інтерфейс не вимірюється";
    IFACE_NO_ROLE_FIX: "set the `role` of {iface} under [[interfaces]] in the config"
        => "задайте `role` для {iface} в [[interfaces]] у конфігурації";

    ICMP_NAME: "icmp permission" => "дозвіл ICMP";
    ICMP_DETAIL: "ping_group_range {range}, gid {gid}" => same;
    ICMP_FIX: "sysctl -w net.ipv4.ping_group_range='0 2147483647' (see deploy/90-linkwatch.conf)"
        => "sysctl -w net.ipv4.ping_group_range='0 2147483647' (див. deploy/90-linkwatch.conf)";
    ICMP_UNREADABLE: "cannot read ping_group_range" => "не вдається прочитати ping_group_range";

    IFACE_NAME: "iface {iface} ({role})" => "інтерфейс {iface} ({role})";
    IFACE_UNREAD: "the link of this interface cannot be read" => "не вдається прочитати стан з'єднання цього інтерфейсу";
    IFACE_MISSING: "not present" => "відсутній";
    IFACE_MISSING_FIX: "check the name `{iface}` with `ip link`" => "перевірте назву `{iface}` командою `ip link`";
    IFACE_NO_CARRIER: "no carrier / not associated" => "немає зв'язку / не під'єднано";
    IFACE_NO_CARRIER_WIFI_FIX: "connect Wi-Fi to the network under test" => "під'єднайте Wi-Fi до мережі, яку перевіряєте";
    IFACE_NO_CARRIER_WIRED_FIX: "plug the cable into a router LAN port" => "під'єднайте кабель до LAN-порту роутера";
    IFACE_NO_IPV4: "no IPv4 address" => "немає адреси IPv4";
    IFACE_NO_IPV4_FIX: "enable DHCP on {iface}" => "увімкніть DHCP на {iface}";
    IFACE_NO_ROUTE: "{ip}, no default route on this interface" => "{ip}, на цьому інтерфейсі немає маршруту за замовчуванням";
    IFACE_NO_ROUTE_FIX: "give {iface} a gateway (a default route with a higher metric is enough)"
        => "дайте {iface} шлюз (достатньо маршруту за замовчуванням із більшою метрикою)";
    GATEWAY_OK: "{ip}, gateway {gw}: {ms} ms" => "{ip}, шлюз {gw}: {ms} мс";
    GATEWAY_ERR: "{ip}, gateway {gw}: {err}" => "{ip}, шлюз {gw}: {err}";
    GATEWAY_SILENT_FIX: "if error is 'permission', see icmp permission; otherwise the router does not answer on {iface}"
        => "якщо помилка 'permission', див. рядок «дозвіл ICMP»; інакше роутер не відповідає на {iface}";
    ROUTE_NAME: "iface {iface} route" => "маршрут інтерфейсу {iface}";
    ROUTE_DETAIL: "default route via {route}: {err}" => "маршрут за замовчуванням через {route}: {err}";
    ROUTE_FIX: "the default route of {iface} goes via {route}, which does not answer; [targets] gateway is {probed}: correct the route or the setting"
        => "маршрут за замовчуванням {iface} іде через {route}, який не відповідає; [targets] gateway — це {probed}: виправте маршрут або налаштування";
    LIVE_NAME: "live path" => "робочий шлях";
    LIVE_NONE: "no monitored interface has an IPv4 address and a reply from its gateway or an internet target"
        => "жоден інтерфейс, що відстежується, не має адреси IPv4 і відповіді від свого шлюзу чи цілі в інтернеті";
    LIVE_FIX: "bring one path up (cable or Wi-Fi, an IPv4 address, a connection that answers ping); the `iface` check lines say what each lacks"
        => "підніміть хоча б один шлях (кабель або Wi-Fi, адреса IPv4, з'єднання, що відповідає на ping); рядки «інтерфейс» кажуть, чого бракує кожному";
    ARP_NAME: "arp (same subnet)" => "ARP (одна підмережа)";
    ARP_DETAIL: "arp_ignore={ignore} arp_announce={announce}" => same;
    ARP_FIX: "install deploy/90-linkwatch.conf to /etc/sysctl.d and run `sysctl --system` (done by install.sh)"
        => "встановіть deploy/90-linkwatch.conf у /etc/sysctl.d і виконайте `sysctl --system` (це робить install.sh)";

    JITTER_NAME: "timer jitter" => "джитер таймера";
    JITTER_DETAIL: "wake-up delay p99 {p99} ms, max {max} ms (100 x 20 ms)" => "затримка пробудження p99 {p99} мс, макс. {max} мс (100 x 20 мс)";
    JITTER_FIX: "the host is busy or throttled; stop heavy jobs (updates, builds, backups) or use a less loaded device"
        => "хост зайнятий або пригальмований; зупиніть важкі задачі (оновлення, збирання, резервні копії) або візьміть менш навантажений пристрій";
    LOOPBACK_NAME: "loopback rtt" => "затримка loopback";
    LOOPBACK_NONE: "no reply from 127.0.0.1" => "немає відповіді від 127.0.0.1";
    LOOPBACK_NONE_FIX: "check the icmp permission line above" => "перевірте рядок «дозвіл ICMP» вище";
    LOOPBACK_DETAIL: "p99 {p99} ms, lost {lost}/20" => "p99 {p99} мс, втрачено {lost}/20";
    LOOPBACK_FIX: "the host's own network stack is slow; RTT spikes may come from this device, not the network"
        => "власний мережевий стек хоста повільний; сплески RTT можуть іти від цього пристрою, а не від мережі";
    PRESSURE_NAME: "cpu/io pressure" => "навантаження CPU/IO";
    PRESSURE_DETAIL: "cpu {cpu} io {io} (PSI some avg10)" => same;
    PRESSURE_FIX: "tasks wait for CPU or disk; probe ticks will be late (overrun). Stop the busy job or use faster storage"
        => "задачі чекають на CPU або диск; такти запитів запізнюватимуться (overrun). Зупиніть навантажену задачу або візьміть швидший накопичувач";
    PROOF_NAME: "path proof {iface}" => "перевірка шляху {iface}";
    PROOF_NONE: "0/5 replies from {gw}" => "0/5 відповідей від {gw}";
    PROOF_LEAK: "{ok}/5 replies from {gw}, but only {delta} packet(s) received on {iface}"
        => "{ok}/5 відповідей від {gw}, але на {iface} отримано лише пакетів: {delta}";
    PROOF_LEAK_FIX: "replies come back on the other interface (ARP flux / rp_filter); install deploy/90-linkwatch.conf and run `sysctl --system`"
        => "відповіді повертаються на інший інтерфейс (ARP flux / rp_filter); встановіть deploy/90-linkwatch.conf і виконайте `sysctl --system`";
    PROOF_OK: "{ok}/5 replies from {gw}, {delta} packet(s) received on {iface}" => "{ok}/5 відповідей від {gw}, на {iface} отримано пакетів: {delta}";

    PORTS_NAME: "gateway ports" => "порти шлюзу";
    #[cfg(any(test, not(feature = "router-audit")))]
    PORTS_SKIPPED: "skipped: this build has no `router-audit` feature" => "пропущено: у цій збірці немає функції `router-audit`";
    #[cfg(any(test, feature = "router-audit"))]
    PORTS_INSECURE: "{gw} insecure open: {list}" => "{gw}, відкриті небезпечні: {list}";
    #[cfg(any(test, feature = "router-audit"))]
    PORTS_INSECURE_FIX: "disable Telnet/FTP in router administration settings" => "вимкніть Telnet/FTP у налаштуваннях адміністрування роутера";
    #[cfg(any(test, feature = "router-audit"))]
    PORTS_NONE: "{gw}: no tested admin ports open" => "{gw}: жоден із перевірених адмін-портів не відкритий";
    #[cfg(any(test, feature = "router-audit"))]
    PORTS_OPEN: "{gw} open: {list}" => "{gw}, відкриті: {list}";
    UPNP_NAME: "router UPnP" => "UPnP роутера";
    UPNP_OK: "{vendor} {model} ({status})" => same;
    UPNP_ROUTER: "router" => "роутер";
    UPNP_ERR: "{gw}: {err}" => same;
    UPNP_FIX: "enable UPnP IGD on the router or set explicit [router] upnp_url" => "увімкніть UPnP IGD на роутері або явно задайте [router] upnp_url";

    TARGET_NAME: "target network" => "цільова мережа";
    TARGET_NO_GATEWAY: "{iface}: no gateway at this moment (no link, no IPv4 address or no default route): not compared"
        => "{iface}: зараз немає шлюзу (немає зв'язку, адреси IPv4 або маршруту за замовчуванням): не порівнюється";
    TARGET_PATH: "{iface}: {wifi}gateway {gw}, {mac}{subnet}" => "{iface}: {wifi}шлюз {gw}, {mac}{subnet}";
    TARGET_WIFI: "Wi-Fi {ssid}, " => same;
    TARGET_SUBNET: ", subnet {subnet}" => ", підмережа {subnet}";
    TARGET_MAC_KNOWN: "MAC known" => "MAC відома";
    TARGET_MAC_UNKNOWN: "gateway MAC not yet known" => "MAC шлюзу ще невідома";
    TARGET_FIRST: "no session yet: the first start opens one" => "сеансу ще немає: перший запуск відкриє його";
    TARGET_UNREADABLE: "cannot read {dir} ({why}): run the check as the service user (`sudo -u linkwatch linkwatch check`)"
        => "не вдається прочитати {dir} ({why}): запустіть перевірку від користувача служби (`sudo -u linkwatch linkwatch check`)";
    TARGET_ASSUMES: "this assumes a start with no --point, --label or --new-session" => "це для запуску без --point, --label і --new-session";
    TARGET_CONTINUES: "the next start continues session {id} ({network}); {assumes}" => "наступний запуск продовжить сеанс {id} ({network}); {assumes}";
    TARGET_SAME_NETWORK: "same network" => "та сама мережа";
    TARGET_NO_COMPARE: "no path to compare" => "немає шляху для порівняння";
    TARGET_NEW: "the next start opens a new session (it does not continue session {previous}: more than 12 h old, or another point, label, note or measurement setting); {assumes}"
        => "наступний запуск відкриє новий сеанс (не продовжить сеанс {previous}: йому понад 12 год, або інша точка, мітка, примітка чи налаштування виміру); {assumes}";
    TARGET_OTHER: "the next start opens a new session: {iface} is on another network than session {previous} ({what} differs); {assumes}"
        => "наступний запуск відкриє новий сеанс: {iface} в іншій мережі, ніж сеанс {previous} (відрізняється {what}); {assumes}";
    TARGET_STEP_SSID: "SSID" => same;
    TARGET_STEP_MAC: "gateway MAC" => "MAC шлюзу";
    TARGET_STEP_IP: "gateway IP or subnet" => "IP шлюзу або підмережа";
    TARGET_OTHER_FIX: "if this run belongs to that session, join its network before the start"
        => "якщо цей замір належить до того сеансу, перед запуском приєднайтеся до його мережі";
    TARGET_SPLIT: "{a} and {b} {how}: the paths do not measure one network" => "{a} і {b} {how}: шляхи вимірюють не одну мережу";
    TARGET_SPLIT_SSID: "are on different Wi-Fi networks" => "у різних мережах Wi-Fi";
    TARGET_SPLIT_GATEWAY: "reach different gateways" => "мають різні шлюзи";
    TARGET_SPLIT_FIX: "connect all paths to the same router and network" => "під'єднайте всі шляхи до одного роутера й однієї мережі";
    TARGET_VPN: "the default route of the host goes through {tunnel} (VPN): probes stay on each path"
        => "маршрут хоста за замовчуванням іде через {tunnel} (VPN): запити лишаються на кожному шляху";
    TARGET_VPN_FIX: "switch the VPN off for a clean night" => "вимкніть VPN, щоб ніч була чистою";
}
