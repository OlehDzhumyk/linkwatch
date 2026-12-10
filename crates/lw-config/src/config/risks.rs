//! The risk codes of the readiness advisor (docs/ADVISOR.md) and which of them a user may accept
//! (`[advisor] accept`). The config checks that key against this table; `check::readiness` uses it.

/// One rule: stable code, the question it spoils, the threshold, blocking flag.
/// Table order is priority order (most damaging first).
pub struct Rule {
    pub code: &'static str,
    pub spoils: &'static str,
    pub threshold: &'static str,
    pub blocking: bool,
}

pub const RULES: &[Rule] = &[
    Rule {
        code: "icmp_permission",
        spoils: "every probe (no ping is possible)",
        threshold: "gid inside net.ipv4.ping_group_range",
        blocking: true,
    },
    Rule { code: "data_dir", spoils: "recording (nothing can be saved)", threshold: "data_dir writable", blocking: true },
    Rule { code: "wifi_blocked", spoils: "the Wi-Fi path (radio is blocked)", threshold: "rfkill soft and hard block off", blocking: true },
    Rule {
        code: "no_live_path",
        spoils: "every answer (no path gets a reply)",
        threshold: "one interface with an IPv4 address and a reply from its gateway or an internet target",
        blocking: true,
    },
    Rule {
        code: "path_isolation",
        spoils: "Wi-Fi vs Ethernet separation (replies return on the wrong interface or path is dead)",
        threshold: "reply arrives on the sending interface, rp_filter < 1, arp_ignore=1 and arp_announce=2 on a shared subnet",
        blocking: true,
    },
    // One dead path does not block: the other paths still measure, and a dead path is often the
    // fault that the run exists to record. With no live path, `no_live_path` blocks.
    // The OS joined no network on a Wi-Fi interface (task 0434). The other paths still measure; with no
    // live path at all, `no_live_path` blocks. linkwatch joins nothing: the fix is an OS step.
    Rule {
        code: "wifi_not_connected",
        spoils: "that path (the OS has joined no Wi-Fi network on it, so it is not measured)",
        threshold: "every monitored Wi-Fi interface is joined to a network",
        blocking: false,
    },
    Rule {
        code: "iface_missing",
        spoils: "that path (it is not measured)",
        threshold: "every monitored interface is present",
        blocking: false,
    },
    Rule {
        code: "iface_no_ipv4",
        spoils: "that path (no probe can go out)",
        threshold: "an IPv4 address on an interface with a carrier",
        blocking: false,
    },
    Rule {
        code: "no_default_route",
        spoils: "that path (it has no gateway to probe)",
        threshold: "a default route on every monitored interface, or [targets] gateway",
        blocking: false,
    },
    // A few pings at one moment, and some routers do not answer ping.
    Rule {
        code: "gateway_silent",
        spoils: "the layer verdict of that path (no answer from its router)",
        threshold: "the gateway answers a ping within 900 ms",
        blocking: false,
    },
    Rule {
        code: "no_wired_path",
        spoils: "Wi-Fi vs router/ISP separation (no wired reference)",
        threshold: "Ethernet present, carrier up, gateway answers",
        blocking: false,
    },
    Rule {
        code: "vpn_active",
        spoils: "ISP and internet verdicts (probes may leave through the tunnel)",
        threshold: "no tunnel interface up",
        blocking: false,
    },
    Rule {
        code: "target_network",
        spoils: "the comparison of the paths and the session that you continue (not one network)",
        threshold: "all paths on the network of the newest session, no VPN on the default route",
        blocking: false,
    },
    Rule { code: "clock_unsynced", spoils: "cross-device compare and router-log matching", threshold: "NTP synchronized", blocking: false },
    Rule { code: "wifi_power_save", spoils: "latency numbers (RTT inflated, jitter added)", threshold: "power_save off", blocking: false },
    Rule {
        code: "bluetooth_24ghz",
        spoils: "Wi-Fi latency numbers (shared 2.4 GHz antenna)",
        threshold: "Bluetooth off, or Wi-Fi not on 2.4 GHz",
        blocking: false,
    },
    Rule { code: "timer_jitter", spoils: "latency numbers (host wake-up delay)", threshold: "wake-up delay p99 < 5 ms", blocking: false },
    Rule {
        code: "host_pressure",
        spoils: "latency numbers and loss (probe ticks run late)",
        threshold: "PSI some avg10 < 5%",
        blocking: false,
    },
    Rule { code: "conntrack_full", spoils: "loss figures (the host drops new flows)", threshold: "conntrack use < 70%", blocking: false },
    Rule {
        code: "two_net_managers",
        spoils: "link-drop causes (managers re-apply routes or DHCP)",
        threshold: "one network manager per interface",
        blocking: false,
    },
    Rule { code: "random_mac", spoils: "router device counts and DHCP/ARP stability", threshold: "permanent MAC address", blocking: false },
    Rule { code: "clock_loose", spoils: "tight cross-device alignment", threshold: "clock max error <= 100 ms", blocking: false },
    Rule {
        code: "disk_low",
        spoils: "run length (recording may stop early)",
        threshold: "free space >= [storage] min_free_bytes",
        blocking: false,
    },
    // Task 0432, docs/ADVISOR.md phase 3: the escalation rule (lw-core `advisor::escalate`) after
    // blinded incidents. Last: the physical steps of the same blind come first.
    Rule {
        code: "escalate_diagnose",
        spoils: "the layer of blinded incidents (the journal is not read)",
        threshold: "fewer than 3 incidents in 7 days end inconclusive with the same blind",
        blocking: false,
    },
    Rule {
        code: "escalate_deep",
        spoils: "the layer of blinded incidents (no trace on an incident)",
        threshold: "fewer than 3 incidents in 7 days end inconclusive with the same blind",
        blocking: false,
    },
];

/// Look up a rule by code.
pub fn rule(code: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.code == code)
}

/// A user may accept every non-blocking risk.
pub fn is_acceptable(code: &str) -> bool {
    rule(code).is_some_and(|r| !r.blocking)
}

pub fn acceptable_codes() -> Vec<&'static str> {
    RULES.iter().filter(|r| !r.blocking).map(|r| r.code).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_code_is_unique_and_known() {
        for (i, r) in RULES.iter().enumerate() {
            assert!(!RULES[..i].iter().any(|o| o.code == r.code), "{}", r.code);
        }
        assert!(is_acceptable("vpn_active") && !is_acceptable("data_dir") && !is_acceptable("nope"));
        for code in ["wifi_not_connected", "iface_missing", "iface_no_ipv4", "no_default_route", "gateway_silent"] {
            assert!(is_acceptable(code), "{code}");
        }
        assert!(rule("no_live_path").is_some_and(|r| r.blocking));
    }

    /// Task 0432: `[advisor] accept` takes the two codes of the escalation rule.
    #[test]
    fn the_escalation_codes_can_be_accepted() {
        for code in ["escalate_diagnose", "escalate_deep"] {
            assert!(is_acceptable(code), "{code}");
        }
        let cfg = crate::Config::from_toml("[advisor]\naccept = [\"escalate_diagnose\"]\n").expect("parse");
        cfg.validate().expect("an accepted escalation code is valid");
        assert_eq!(cfg.advisor.accept, ["escalate_diagnose"]);
    }
}
