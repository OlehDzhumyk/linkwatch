//! The union of the three old tables (task 0492): lw-support-report `redact` (pack), lw-notify
//! `redact` (push) and lw-web `guest_view::scrub_text` (guest), plus review 0491 r1 f1/f5 and r2 f2.
//! Each row: the text and what each audience reads, in the order pack standard, pack strict, push,
//! guest. `=` is the text as it is. Only documentation values and made-up names are used.

use crate::redact::{Audience, mask_text, masked_values};
use std::borrow::Cow;

const SAME: &str = "=";
const AUDIENCES: [Audience<'static>; 4] = [Audience::PackStandard, Audience::PackStrict, Audience::Push { owned: &[] }, Audience::Guest];

type Row = (&'static str, [&'static str; 4]);

/// MAC addresses in each form (pack table), after `:` or a hex letter (0491 r1 f5), EUI-64.
const MACS: &[Row] = &[
    ("gw 02:00:5e:11:22:33 up", ["gw 02:00:5e:xx:xx:xx up", "gw 02:00:5e:xx:xx:xx up", "gw <mac> up", "gw [hidden] up"]),
    ("02-00-5E-AA-BB-CC", ["02-00-5e-xx-xx-xx", "02-00-5e-xx-xx-xx", "<mac>", "[hidden]"]),
    ("mac 02005eaabbcc.", ["mac 02005exxxxxx.", "mac 02005exxxxxx.", "mac <mac>.", "mac [hidden]."]),
    ("0200.5eaa.bbcc", ["0200.5exx.xxxx", "0200.5exx.xxxx", "<mac>", "[hidden]"]),
    ("at 202611291234 v1.2.3", [SAME, SAME, SAME, SAME]),
    ("hash 02005eaabbcc00ff", [SAME, SAME, SAME, SAME]),
    (
        "from 02:aa:bb:cc:dd:ee to 02-AA-BB-CC-DD-EF.",
        [
            "from 02:aa:bb:xx:xx:xx to 02-aa-bb-xx-xx-xx.",
            "from 02:aa:bb:xx:xx:xx to 02-aa-bb-xx-xx-xx.",
            "from <mac> to <mac>.",
            "from [hidden] to [hidden].",
        ],
    ),
    (
        "bssid:02:00:00:00:00:09 seen",
        ["bssid:02:00:00:xx:xx:xx seen", "bssid:02:00:00:xx:xx:xx seen", "bssid:<mac> seen", "bssid:[hidden] seen"],
    ),
    (
        "bssid:02-00-00-00-00-09 seen",
        ["bssid:02-00-00-xx-xx-xx seen", "bssid:02-00-00-xx-xx-xx seen", "bssid:<mac> seen", "bssid:[hidden] seen"],
    ),
    ("mac:02:aa:bb:cc:dd:ee", ["mac:02:aa:bb:xx:xx:xx", "mac:02:aa:bb:xx:xx:xx", "mac:<mac>", "mac:[hidden]"]),
    ("bad02:aa:bb:cc:dd:ee", ["bad02:aa:bb:xx:xx:xx", "bad02:aa:bb:xx:xx:xx", "bad<mac>", "bad[hidden]"]),
    (
        "eui 02:aa:bb:cc:dd:ee:ff:00 seen",
        ["eui 02:aa:bb:xx:xx:xx:xx:xx seen", "eui 02:aa:bb:xx:xx:xx:xx:xx seen", "eui <mac> seen", "eui [hidden] seen"],
    ),
];

/// IPv4 by scope: a LAN address, a documentation or other non-global one, a global one.
const IPV4: &[Row] = &[
    ("gw 10.1.2.1 up", [SAME, "gw 192.0.2.1 up", "gw <private address> up", "gw [hidden] up"]),
    ("host 10.1.2.77, next", [SAME, "host 192.0.2.10, next", "host <private address>, next", "host [hidden], next"]),
    ("net 10.1.2.0/24 ok", [SAME, "net 192.0.2.0/24 ok", "net <private address>/24 ok", "net [hidden]/24 ok"]),
    ("wan 203.0.113.9 ok", [SAME, "wan 198.51.100.1 ok", "wan <private address> ok", "wan [hidden] ok"]),
    ("lost 10.1.2.77.", [SAME, "lost 192.0.2.10.", "lost <private address>.", "lost [hidden]."]),
    (
        "lost 10.1.2.77. Next 203.0.113.9.",
        [SAME, "lost 192.0.2.10. Next 198.51.100.1.", "lost <private address>. Next <private address>.", "lost [hidden]. Next [hidden]."],
    ),
    ("net 10.1.2.0/24.", [SAME, "net 192.0.2.0/24.", "net <private address>/24.", "net [hidden]/24."]),
    ("(10.1.2.77.)", [SAME, "(192.0.2.10.)", "(<private address>.)", "([hidden].)"]),
    ("dns 10.1.2.77..\n", [SAME, "dns 192.0.2.10..\n", "dns <private address>..\n", "dns [hidden]..\n"]),
    // A longer dotted number is no address. A host name that starts with an address shows it
    // (the push masked it, task 0492): it is masked.
    (
        "v1.2.3.4.5 and 10.1.2.77.example",
        [SAME, "v1.2.3.4.5 and 192.0.2.10.example", "v1.2.3.4.5 and <private address>.example", "v1.2.3.4.5 and [hidden].example"],
    ),
    // An address after the dot of a word is a host name part (`app.<ip>.nip.io`): the guest view hid
    // it (review 0492 r1 f1). After the dot of a number it is no address (`x1.10.0.0.1`).
    (
        "app.192.168.1.5.nip.io at.10.0.0.1",
        [
            SAME,
            "app.192.0.2.10.nip.io at.192.0.2.1",
            "app.<private address>.nip.io at.<private address>",
            "app.[hidden].nip.io at.[hidden]",
        ],
    ),
    ("x1.10.0.0.1 v1.2.3.4.5", [SAME, SAME, SAME, SAME]),
    ("at 12:30:45 version 1.2.3.4 ch 36", [SAME, "at 12:30:45 version 198.51.100.1 ch 36", SAME, "at 12:30:45 version [hidden] ch 36"]),
    ("upstream:192.168.1.1 lost", [SAME, "upstream:192.0.2.1 lost", "upstream:<private address> lost", "upstream:[hidden] lost"]),
    ("a:192.168.1.1", [SAME, "a:192.0.2.1", "a:<private address>", "a:[hidden]"]),
    ("dns:10.0.0.1:53 slow", [SAME, "dns:192.0.2.1:53 slow", "dns:<private address>:53 slow", "dns:[hidden]:53 slow"]),
    ("upstream:8.8.8.8 up", [SAME, "upstream:198.51.100.1 up", SAME, "upstream:[hidden] up"]),
    ("peer 224.0.0.1 lost", [SAME, "peer 198.51.100.1 lost", "peer <private address> lost", "peer [hidden] lost"]),
    ("peer 198.18.0.1 lost", [SAME, "peer 198.51.100.1 lost", "peer <private address> lost", "peer [hidden] lost"]),
    ("peer 0.1.2.3 lost", [SAME, "peer 198.51.100.1 lost", "peer <private address> lost", "peer [hidden] lost"]),
    ("peer 255.255.255.255 lost", [SAME, "peer 198.51.100.1 lost", "peer <private address> lost", "peer [hidden] lost"]),
    ("peer 239.255.255.250 lost", [SAME, "peer 198.51.100.1 lost", "peer <private address> lost", "peer [hidden] lost"]),
    (
        "gateway 192.0.2.1 MAC changed",
        [SAME, "gateway 198.51.100.1 MAC changed", "gateway <private address> MAC changed", "gateway [hidden] MAC changed"],
    ),
    (
        "hop 203.0.113.1:53, range 10.0.0.1-10.0.0.9",
        [
            SAME,
            "hop 198.51.100.1:53, range 192.0.2.1-192.0.2.10",
            "hop <private address>:53, range <private address>-<private address>",
            "hop [hidden]:53, range [hidden]-[hidden]",
        ],
    ),
    ("subnet 192.0.2.0/24 ends.", [SAME, "subnet 198.51.100.0/24 ends.", "subnet <private address>/24 ends.", "subnet [hidden]/24 ends."]),
    ("Привіт 192.0.2.7 світ", [SAME, "Привіт 198.51.100.1 світ", "Привіт <private address> світ", "Привіт [hidden] світ"]),
    ("peer 8.8.8.8 up", [SAME, "peer 198.51.100.1 up", SAME, "peer [hidden] up"]),
];

/// IPv6 by scope (link-local, ULA, documentation, mapped IPv4, 6to4, global), with a zone, a
/// port, a prefix and after a label.
const IPV6: &[Row] = &[
    (
        "wan 2001:db8:abcd:12::5, lan [2001:db8:ffff::7]:443, pd 2001:db8:1234::/56. ll fe80::1ff:fe23:4567:890a%wlo1 end",
        [
            SAME,
            "wan 2001:db8:1::10, lan [2001:db8:1::10]:443, pd 2001:db8:1::/56. ll 2001:db8::10 end",
            "wan <private address>, lan [<private address>]:443, pd <private address>/56. ll <private address> end",
            "wan [hidden], lan [[hidden]]:443, pd [hidden]/56. ll [hidden]%wlo1 end",
        ],
    ),
    // `::1` and `::` name no network in a pack; a word glued to an address does not hide it.
    (
        "at 12:30:45.123 ::1 and :: in std::vector xcafe::1 done",
        [
            SAME,
            "at 12:30:45.123 ::1 and :: in std::vector x2001:db8:1::10 done",
            "at 12:30:45.123 <private address> and :: in std::vector x<private address> done",
            "at 12:30:45.123 [hidden] and :: in std::vector x[hidden] done",
        ],
    ),
    (
        "gateway fe80::0211:22ff:fe33:4455 lost",
        [SAME, "gateway 2001:db8::10 lost", "gateway <private address> lost", "gateway [hidden] lost"],
    ),
    (
        "DHCP server changed from fd12:3456::1 to fd12:3456::2",
        [
            SAME,
            "DHCP server changed from 2001:db8::10 to 2001:db8::10",
            "DHCP server changed from <private address> to <private address>",
            "DHCP server changed from [hidden] to [hidden]",
        ],
    ),
    (
        "DNS [fe80::1]:53 timed out",
        [SAME, "DNS [2001:db8::10]:53 timed out", "DNS [<private address>]:53 timed out", "DNS [[hidden]]:53 timed out"],
    ),
    (
        "gateway fe80::1%wlan0 changed",
        [SAME, "gateway 2001:db8::10 changed", "gateway <private address> changed", "gateway [hidden]%wlan0 changed"],
    ),
    ("gateway fe80::1%wlan0.", [SAME, "gateway 2001:db8::10.", "gateway <private address>.", "gateway [hidden]%wlan0."]),
    ("peer ::ffff:192.168.1.1 gone", [SAME, "peer 2001:db8::10 gone", "peer <private address> gone", "peer [hidden] gone"]),
    ("loopback ::1 answered", [SAME, SAME, "loopback <private address> answered", "loopback [hidden] answered"]),
    (
        "ULA fc00::5, then fdff:ffff::9.",
        [SAME, "ULA 2001:db8::10, then 2001:db8::10.", "ULA <private address>, then <private address>.", "ULA [hidden], then [hidden]."],
    ),
    ("DNS 2001:4860:4860::8888 answered", [SAME, "DNS 2001:db8:1::10 answered", SAME, "DNS [hidden] answered"]),
    ("peer ::ffff:8.8.8.8 up", [SAME, "peer 2001:db8:1::10 up", SAME, "peer [hidden] up"]),
    // A global address with a dotted tail that is not global: the push hid the tail (review 0492 r1
    // f2); a zone after it stays.
    ("via 2001:4860::10.0.0.1 ok", [SAME, "via 2001:db8:1::10 ok", "via 2001:4860::<private address> ok", "via [hidden] ok"]),
    (
        "via 2001:4860::192.168.1.5%eth0 up",
        [SAME, "via 2001:db8:1::10 up", "via 2001:4860::<private address>%eth0 up", "via [hidden]%eth0 up"],
    ),
    ("via 2001:4860::8.8.8.8 ok", [SAME, "via 2001:db8:1::10 ok", SAME, "via [hidden] ok"]),
    ("relay 2002:c0a8:101::1 up", [SAME, "relay 2001:db8:1::10 up", "relay <private address> up", "relay [hidden] up"]),
    ("relay 2002:808:808::1 up", [SAME, "relay 2001:db8:1::10 up", SAME, "relay [hidden] up"]),
    ("a :: b and :: alone", [SAME, SAME, SAME, SAME]),
    // Where an address ends: its zone, a dot inside the zone, a colon or a full stop after it
    // (lw-notify redact_v6 rows).
    ("fe80::1%eth0.10 next", [SAME, "2001:db8::10 next", "<private address> next", "[hidden]%eth0.10 next"]),
    ("fe80::1: down", [SAME, "2001:db8::10: down", "<private address>: down", "[hidden]: down"]),
    ("fe80::1. Next", [SAME, "2001:db8::10. Next", "<private address>. Next", "[hidden]. Next"]),
    ("fe80::1% x", [SAME, "2001:db8::10% x", "<private address>% x", "[hidden]% x"]),
    ("fd12:3456::1]:53", [SAME, "2001:db8::10]:53", "<private address>]:53", "[hidden]]:53"]),
    ("fd12:3456::", [SAME, "2001:db8::10", "<private address>", "[hidden]"]),
    ("ab:cd fe80 2001", [SAME, SAME, SAME, SAME]),
    ("gateway:fe80::1 lost", [SAME, "gateway:2001:db8::10 lost", "gateway:<private address> lost", "gateway:[hidden] lost"]),
    ("dns:fd12:3456::7", [SAME, "dns:2001:db8::10", "dns:<private address>", "dns:[hidden]"]),
    ("x:::1 up", [SAME, SAME, "x:<private address> up", "x:[hidden] up"]),
    ("cafe:fe80::1 lost", [SAME, "2001:db8:1::10 lost", "<private address> lost", "[hidden] lost"]),
    ("added:fe80::1", [SAME, "added:2001:db8::10", "added:<private address>", "added:[hidden]"]),
    ("faded:fd00::1", [SAME, "faded:2001:db8::10", "faded:<private address>", "faded:[hidden]"]),
    ("FACADE:FE80::1", [SAME, "FACADE:2001:db8::10", "FACADE:<private address>", "FACADE:[hidden]"]),
    ("deadbeef:fe80::1", [SAME, "deadbeef:2001:db8::10", "deadbeef:<private address>", "deadbeef:[hidden]"]),
    ("eth0.12345:fe80::1", [SAME, "eth0.12345:2001:db8::10", "eth0.12345:<private address>", "eth0.12345:[hidden]"]),
    ("x :fe80::1", [SAME, "x :2001:db8::10", "x :<private address>", "x :[hidden]"]),
    ("é:fd00::1", [SAME, "é:2001:db8::10", "é:<private address>", "é:[hidden]"]),
    ("шлюз:fe80::1", [SAME, "шлюз:2001:db8::10", "шлюз:<private address>", "шлюз:[hidden]"]),
    ("gateway:2001:4860:4860::8888 up", [SAME, "gateway:2001:db8:1::10 up", SAME, "gateway:[hidden] up"]),
    ("time:12:30:45 hex dead:beef", [SAME, SAME, SAME, SAME]),
    // Code glued to a word is no address: one group only (task 0492; the guest view hid `d::`).
    ("err std::io::Error in Foo::bad", [SAME, SAME, SAME, SAME]),
    (
        "via fe80::1%wlo1 and 2001:db8::",
        [SAME, "via 2001:db8::10 and 2001:db8:1::10", "via <private address> and <private address>", "via [hidden]%wlo1 and [hidden]"],
    ),
    ("at 10:00:05 on 2026-01-15T10:00:05Z v0.13.0 12.5 ms", [SAME, SAME, SAME, SAME]),
    // Task 0540 f7: a dot or a colon and a hex-like word after the address, and an 8-group
    // address with a port. The longest address before the last `.` or `:` is read.
    ("fd00::1.dev", [SAME, "2001:db8::10.dev", "<private address>.dev", "[hidden].dev"]),
    ("fe80::1.After", [SAME, "2001:db8::10.After", "<private address>.After", "[hidden].After"]),
    ("fe80::1:deadbeef", [SAME, "2001:db8::10:deadbeef", "<private address>:deadbeef", "[hidden]:deadbeef"]),
    ("dns 2606:4700:1:2:3:4:5:6:53 slow", [SAME, "dns 2001:db8:1::10:53 slow", SAME, "dns [hidden]:53 slow"]),
    ("dns 2001:db8:1:2:3:4:5:6:53 slow", [SAME, "dns 2001:db8:1::10:53 slow", "dns <private address>:53 slow", "dns [hidden]:53 slow"]),
];

/// Task 0553: an IPv6 form inside a word is code when it has the form of a path (`core::cell` holds
/// `e::ce`) and no network gives out its first group. The other rows are full addresses that touch
/// a word, a zone, a port, a range or a prefix: they were masked before and stay masked.
const CODE_OR_V6: &[Row] = &[
    ("core::cell::BorrowError", [SAME, SAME, SAME, SAME]),
    ("std::fs::File sha2::core base64::decode cafe::open", [SAME, SAME, SAME, SAME]),
    ("<T>::default() at lw_core::decide.", [SAME, SAME, SAME, SAME]),
    ("serde::de::Error", [SAME, SAME, SAME, SAME]),
    // The first group is glued to a hex word: its tail was masked and stays masked.
    ("node2001:db8::abz", [SAME, "node2001:2001:db8:1::10z", "node2001:<private address>z", "node2001:[hidden]z"]),
    ("nodefe80::ab::cell", [SAME, "nodefe80::2001:db8:1::10ll", "nodefe80::<private address>ll", "nodefe80::[hidden]ll"]),
    ("core::fe80::1 up", [SAME, "core::2001:db8::10 up", "core::<private address> up", "core::[hidden] up"]),
    ("xa::b10.0.0.1", [SAME, "x2001:db8:1::10.0.0.1", "x<private address>.0.0.1", "x[hidden].0.0.1"]),
    ("ip 2001:db8::1 end", [SAME, "ip 2001:db8:1::10 end", "ip <private address> end", "ip [hidden] end"]),
    ("[2001:db8::1]:80", [SAME, "[2001:db8:1::10]:80", "[<private address>]:80", "[[hidden]]:80"]),
    ("id:2001:db8::1", [SAME, "i2001:db8:1::10", "i<private address>", "i[hidden]"]),
    ("addr2001:db8::1", [SAME, "addr2001:db8:1::10", "addr<private address>", "addr[hidden]"]),
    ("2001:db8::1x", [SAME, "2001:db8:1::10x", "<private address>x", "[hidden]x"]),
    (
        "gwfe80::ax gwfdab::cd",
        [SAME, "gw2001:db8::10x gw2001:db8::10", "gw<private address>x gw<private address>", "gw[hidden]x gw[hidden]"],
    ),
    ("::1", [SAME, SAME, "<private address>", "[hidden]"]),
    ("::1x", [SAME, "::1x", "<private address>x", "[hidden]x"]),
    ("fe80::1%wlan0", [SAME, "2001:db8::10", "<private address>", "[hidden]%wlan0"]),
    ("fe80::1-fe80::9", [SAME, "2001:db8::10-2001:db8::10", "<private address>-<private address>", "[hidden]-[hidden]"]),
    // Two path names of hex digits only cannot be told from an address: masked (privacy first).
    ("a::b", [SAME, "2001:db8:1::10", "<private address>", "[hidden]"]),
    (
        "xab::cd/64 xab::cd%eth0",
        [SAME, "x2001:db8:1::/64 x2001:db8:1::10", "x<private address>/64 x<private address>", "x[hidden]/64 x[hidden]%eth0"],
    ),
];

/// SSIDs in every form: a JSON key, `key=value`, a word and a value, quoted (escaped quotes
/// counted, 0491 r1 f1 and r2 f2), HTML quotes, a quote that never ends.
const SSIDS: &[Row] = &[
    (
        r#"{"ssid":"HomeNet","signal":-50}"#,
        [SAME, r#"{"ssid":"[hidden-ssid]","signal":-50}"#, r#"{"ssid":"<ssid>","signal":-50}"#, r#"{"ssid":"[hidden]","signal":-50}"#],
    ),
    ("ssid=HomeNet signal=-50", [SAME, "ssid=[hidden-ssid] signal=-50", "ssid=<ssid> signal=-50", "ssid=[hidden] signal=-50"]),
    ("SSID Home Network, signal -50", [SAME, "SSID [hidden-ssid], signal -50", "SSID <ssid>, signal -50", "SSID [hidden], signal -50"]),
    ("SSID: Home Network (5 GHz)", [SAME, "SSID: [hidden-ssid] (5 GHz)", "SSID: <ssid> (5 GHz)", "SSID: [hidden] (5 GHz)"]),
    (r#"Ssid "Home Network" ok"#, [SAME, r#"Ssid "[hidden-ssid]" ok"#, r#"Ssid "<ssid>" ok"#, r#"Ssid "[hidden]" ok"#]),
    ("the SSID is HomeNet", [SAME, "the SSID is [hidden-ssid]", "the SSID is <ssid>", "the SSID is [hidden]"]),
    ("SSID\tHomeNet", [SAME, "SSID\t[hidden-ssid]", "SSID\t<ssid>", "SSID\t[hidden]"]),
    ("ssid=My Home WiFi signal=-50", [SAME, "ssid=[hidden-ssid] signal=-50", "ssid=<ssid> signal=-50", "ssid=[hidden] signal=-50"]),
    ("ssid=My Home WiFi", [SAME, "ssid=[hidden-ssid]", "ssid=<ssid>", "ssid=[hidden]"]),
    ("ssid=Home Net\tfreq=5180", [SAME, "ssid=[hidden-ssid]\tfreq=5180", "ssid=<ssid>\tfreq=5180", "ssid=[hidden]\tfreq=5180"]),
    ("ssid=Home Net, ok", [SAME, "ssid=[hidden-ssid], ok", "ssid=<ssid>, ok", "ssid=[hidden], ok"]),
    (
        "ssid=My Home WiFi signal=-50 bssid=02:00:5e:11:22:33",
        [
            "ssid=My Home WiFi signal=-50 bssid=02:00:5e:xx:xx:xx",
            "ssid=[hidden-ssid] signal=-50 bssid=02:00:5e:xx:xx:xx",
            "ssid=<ssid> signal=-50 bssid=<mac>",
            "ssid=[hidden] signal=-50 bssid=[hidden]",
        ],
    ),
    ("SSID Home Net\nline two", [SAME, "SSID [hidden-ssid]\nline two", "SSID <ssid>\nline two", "SSID [hidden]\nline two"]),
    (
        "bssid is 02:00:5e:11:22:33; SSIDs",
        ["bssid is 02:00:5e:xx:xx:xx; SSIDs", "bssid is 02:00:5e:xx:xx:xx; SSIDs", "bssid is <mac>; SSIDs", "bssid is [hidden]; SSIDs"],
    ),
    (
        r#"[wlo1] unknown BSSID 02:00:00:00:00:09 (ch Some(6), Some(-40.0) dBm) advertising our SSID "PlaceholderNet-7""#,
        [
            r#"[wlo1] unknown BSSID 02:00:00:xx:xx:xx (ch Some(6), Some(-40.0) dBm) advertising our SSID "PlaceholderNet-7""#,
            r#"[wlo1] unknown BSSID 02:00:00:xx:xx:xx (ch Some(6), Some(-40.0) dBm) advertising our SSID "[hidden-ssid]""#,
            "[wlo1] unknown BSSID <mac> (ch Some(6), Some(-40.0) dBm) advertising our network",
            r#"[wlo1] unknown BSSID [hidden] (ch Some(6), Some(-40.0) dBm) advertising our SSID "[hidden]""#,
        ],
    ),
    (
        r#"advertising our SSID "Say \"hi\" \\ home", ch 6"#,
        [
            SAME,
            r#"advertising our SSID "[hidden-ssid]", ch 6"#,
            "advertising our network, ch 6",
            r#"advertising our SSID "[hidden]", ch 6"#,
        ],
    ),
    (
        r#"advertising our SSID "fe80::1", ch 6"#,
        [
            SAME,
            r#"advertising our SSID "[hidden-ssid]", ch 6"#,
            "advertising our network, ch 6",
            r#"advertising our SSID "[hidden]", ch 6"#,
        ],
    ),
    (
        r#"advertising our SSID "Place"#,
        [SAME, r#"advertising our SSID "[hidden-ssid]"#, "advertising our network", r#"advertising our SSID "[hidden]"#],
    ),
    (
        r#"advertising our SSID "Home \"7\" Net" now"#,
        [SAME, r#"advertising our SSID "[hidden-ssid]" now"#, "advertising our network now", r#"advertising our SSID "[hidden]" now"#],
    ),
    (r#"our SSID "Cafe\\" now"#, [SAME, r#"our SSID "[hidden-ssid]" now"#, "our network now", r#"our SSID "[hidden]" now"#]),
    (r#"SSID "a\\\"b" x"#, [SAME, r#"SSID "[hidden-ssid]" x"#, r#"SSID "<ssid>" x"#, r#"SSID "[hidden]" x"#]),
    // Task 0540 f9: quotes escaped with `\` (JSON in JSON), a name in brackets.
    (
        r#"advertising our SSID \"HomeNet\" now"#,
        [
            SAME,
            r#"advertising our SSID \"[hidden-ssid]\" now"#,
            r#"advertising our SSID \"<ssid>\" now"#,
            r#"advertising our SSID \"[hidden]\" now"#,
        ],
    ),
    (
        r#"{\"ssid\":\"HomeNet\",\"signal\":-50}"#,
        [
            SAME,
            r#"{\"ssid\":\"[hidden-ssid]\",\"signal\":-50}"#,
            r#"{\"ssid\":\"<ssid>\",\"signal\":-50}"#,
            r#"{\"ssid\":\"[hidden]\",\"signal\":-50}"#,
        ],
    ),
    // Review 0540 f1: in JSON in JSON a run of 1 or 5 `\` before `"` closes the name; 3 is a
    // literal quote. An even run is no escaped form: the name runs on (privacy first).
    (r#"SSID \"a\\\"b\" x"#, [SAME, r#"SSID \"[hidden-ssid]\" x"#, r#"SSID \"<ssid>\" x"#, r#"SSID \"[hidden]\" x"#]),
    (r#"SSID \"\\\"q\\\"\" x"#, [SAME, r#"SSID \"[hidden-ssid]\" x"#, r#"SSID \"<ssid>\" x"#, r#"SSID \"[hidden]\" x"#]),
    (r#"SSID \"a\\\\\" x"#, [SAME, r#"SSID \"[hidden-ssid]\" x"#, r#"SSID \"<ssid>\" x"#, r#"SSID \"[hidden]\" x"#]),
    (r#"SSID \"a\\\\\\\"b\\\\\" x"#, [SAME, r#"SSID \"[hidden-ssid]\" x"#, r#"SSID \"<ssid>\" x"#, r#"SSID \"[hidden]\" x"#]),
    (r#"SSID \"a\\" b"#, [SAME, r#"SSID \"[hidden-ssid]"#, r#"SSID \"<ssid>"#, r#"SSID \"[hidden]"#]),
    (r#"SSID \"a\\\\" b"#, [SAME, r#"SSID \"[hidden-ssid]"#, r#"SSID \"<ssid>"#, r#"SSID \"[hidden]"#]),
    (r#"SSID \"a\\\\\\" b"#, [SAME, r#"SSID \"[hidden-ssid]"#, r#"SSID \"<ssid>"#, r#"SSID \"[hidden]"#]),
    ("SSID: (HomeNet) on", [SAME, "SSID: ([hidden-ssid]) on", "SSID: (<ssid>) on", "SSID: ([hidden]) on"]),
    (
        "SSID &quot;Flat&quot; in HTML",
        [SAME, "SSID &quot;[hidden-ssid]&quot; in HTML", "SSID &quot;<ssid>&quot; in HTML", "SSID &quot;[hidden]&quot; in HTML"],
    ),
];

/// Interface names made from a MAC become their kind for every reader, a guest too (task 0518);
/// every other name stays.
const IFACES: &[Row] = &[
    (
        "ISP hop unreachable on wlx00c0ca123456",
        [
            "ISP hop unreachable on wifi-usb",
            "ISP hop unreachable on wifi-usb",
            "ISP hop unreachable on wifi-usb",
            "ISP hop unreachable on wifi-usb",
        ],
    ),
    (
        "[enx00e04c680001] gateway lost",
        ["[eth-usb] gateway lost", "[eth-usb] gateway lost", "[eth-usb] gateway lost", "[eth-usb] gateway lost"],
    ),
    ("wwx0a1b2c3d4e5f: down", ["wwan-usb: down", "wwan-usb: down", "wwan-usb: down", "wwan-usb: down"]),
    (
        "power save on wlxA0B1C2D3E4F5; wlan0 fine",
        [
            "power save on wifi-usb; wlan0 fine",
            "power save on wifi-usb; wlan0 fine",
            "power save on wifi-usb; wlan0 fine",
            "power save on wifi-usb; wlan0 fine",
        ],
    ),
    ("wlan0 wlan0abc eth0 wlo1 enp0s31f6", [SAME, SAME, SAME, SAME]),
    ("wlx00c0ca12345 wlx00c0ca1234567 xwlx00c0ca123456", [SAME, SAME, SAME, SAME]),
    (
        "wlx00c0ca123456 cafe beef dead:beef ::",
        [
            "wifi-usb cafe beef dead:beef ::",
            "wifi-usb cafe beef dead:beef ::",
            "wifi-usb cafe beef dead:beef ::",
            "wifi-usb cafe beef dead:beef ::",
        ],
    ),
    // After the zone of an address: the zone name is the interface (review 0492 r1 f3).
    (
        "gateway fe80::1%wlx00c0ca123456 lost",
        ["gateway fe80::1%wifi-usb lost", "gateway 2001:db8::10 lost", "gateway <private address> lost", "gateway [hidden]%wifi-usb lost"],
    ),
    // Task 0540 f8: an address that the reader keeps still has its zone read.
    (
        "DNS 2001:4860:4860::8888%wlx00c0ca123456 failed",
        [
            "DNS 2001:4860:4860::8888%wifi-usb failed",
            "DNS 2001:db8:1::10 failed",
            "DNS 2001:4860:4860::8888%wifi-usb failed",
            "DNS [hidden]%wifi-usb failed",
        ],
    ),
    // Review 0545 f8: a hex and colon run of more than 8 groups. Each address in it is read as
    // its own value: the tail after the first address is no part of that address.
    ("ip 1:2:3:4:5:6:7:8:9 next", [SAME, "ip 2001:db8:1::10:9 next", "ip <private address>:9 next", "ip [hidden]:9 next"]),
    (
        "ip 1:2:3:4:5:6:7:8:2001:db8:a:b:c:d:e:f end",
        [SAME, "ip 2001:db8:1::10:2001:db8:1::10 end", "ip <private address>:<private address> end", "ip [hidden]:[hidden] end"],
    ),
    (
        "ip 1:2:3:4:5:6:7:8:fd12:3456::1 end",
        [SAME, "ip 2001:db8:1::10:2001:db8::10 end", "ip <private address>:<private address> end", "ip [hidden]:[hidden] end"],
    ),
    (
        "ip fe80::1:2:3:4:5:6:fd12:3456::9:1:2:3:4:5:6:7:8 end",
        [
            SAME,
            "ip 2001:db8::10:2001:db8::10:5:6:7:8 end",
            "ip <private address>:<private address>:5:6:7:8 end",
            "ip [hidden]:[hidden]:5:6:7:8 end",
        ],
    ),
    (
        "loopback ::1%wlx00c0ca123456",
        ["loopback ::1%wifi-usb", "loopback ::1%wifi-usb", "loopback <private address>", "loopback [hidden]%wifi-usb"],
    ),
];

#[test]
fn each_audience_reads_each_form_as_its_table_row_says() {
    let mut failed = Vec::new();
    let mut cases = 0;
    for (text, shown) in [MACS, IPV4, IPV6, CODE_OR_V6, SSIDS, IFACES].concat() {
        for (to, want) in AUDIENCES.iter().zip(shown) {
            let want = if want == SAME { text } else { want };
            let got = mask_text(text, *to);
            cases += 1;
            if got != want {
                failed.push(format!("{to:?} {text:?}\n   got {got:?}\n  want {want:?}"));
            }
        }
    }
    assert!(failed.is_empty(), "{} of {cases} cases fail:\n{}", failed.len(), failed.join("\n"));
}

/// Task 0763: a caller that hides more than the masker gets the places in the full text. The word
/// `SSID` is outside, `cafe::` is a path of code, and a pack may show `::1`.
#[test]
fn the_places_of_the_values_are_the_parts_that_change() {
    let text = "cafe::open ::1 is at 10.0.0.1/24, SSID \"Home\" 02:00:5e:11:22:33";
    let found = masked_values(text, Audience::PackStrict);
    let got: Vec<(&str, &str)> = found.iter().map(|v| (&text[v.place.clone()], v.shown.as_str())).collect();
    assert_eq!(got, [("10.0.0.1", "192.0.2.0"), ("Home", "[hidden-ssid]"), ("02:00:5e:11:22:33", "02:00:5e:xx:xx:xx")]);
}

/// A text with nothing to mask comes back borrowed: the guest view drops an object key only when
/// its text changes.
#[test]
fn a_text_with_nothing_to_mask_is_not_copied() {
    for to in AUDIENCES {
        assert!(matches!(mask_text("at 10:00:05 v0.13.0 wlan0 ::", to), Cow::Borrowed(_)), "{to:?}");
    }
}

/// A global address in a /64 prefix of this host names the home (lw-notify `local_prefixes`).
#[test]
fn a_host_prefix_makes_a_global_address_private_in_a_push() {
    // 3fff::/20 (RFC 9637) is a documentation range that is global here; 2001:db8::/32 is never
    // global, so a push hides it with no owned prefix and the test could not fail (task 0545).
    let owned = [[0x3f, 0xff, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab]];
    let push = Audience::Push { owned: &owned };
    assert_eq!(mask_text("host 3fff:123:4567:89ab::42 up", push), "host <private address> up");
    assert_eq!(mask_text("host 3fff:123:4567:89ac::42 up", push), "host 3fff:123:4567:89ac::42 up", "a neighbour /64");
    assert_eq!(mask_text("host 3fff:123:4567:89ab::42 up", Audience::Push { owned: &[] }), "host 3fff:123:4567:89ab::42 up");
    // Task 0540 f7: 8 groups and a port; the tail after the first group is a global address too.
    // No documentation range has a global tail: this address is made up, in 2000::/3.
    let owned = [[0x2a, 0x00, 0x20, 0x01, 0x56, 0x78, 0x9a, 0xbc]];
    let push = Audience::Push { owned: &owned };
    assert_eq!(mask_text("dns 2a00:2001:5678:9abc:1:2:3:4:53 slow", push), "dns <private address>:53 slow");
}

/// Review 0540 f2: a hostile run of hex digits and colons costs linear time for each reader. An
/// address text is at most 45 bytes, so the parse of one run is capped. The base grew as L^3: 0.4 s
/// for 4 KiB of `1:` in a debug build, so about 30 minutes for the 64 KiB text. After the fix all
/// texts and readers take about 0.3 s. The test runs them in a thread and waits a fixed 30 s
/// (100 times the linear time), so the cubic version fails after that time and does not hang.
#[test]
#[expect(clippy::disallowed_methods, reason = "the test thread bounds the time of a cubic search; product code starts none")]
fn a_long_hex_and_colon_run_is_masked_in_linear_time() {
    let texts = ["1:".repeat(2048), "ab:".repeat(1667), "f".repeat(5000) + &":".repeat(5000), "1:".repeat(32768), "f:".repeat(32768)];
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for text in &texts {
            for to in AUDIENCES {
                let _ = mask_text(text, to);
            }
        }
        let _ = tx.send(());
    });
    rx.recv_timeout(std::time::Duration::from_secs(30)).expect("the masker is not linear in a long hex and colon run");
}
