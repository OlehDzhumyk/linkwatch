//! Tests of the configuration: defaults, parsing and validation.

use super::*;

#[test]
fn empty_config_is_valid() {
    let c: Config = toml::from_str("").unwrap();
    c.validate().unwrap();
}

#[test]
fn profile_sets_intervals_and_explicit_values_win() {
    let c = Config::from_toml("profile = 'light'\n[intervals]\ndns_s = 7\n").unwrap();
    assert_eq!(c.intervals.probe_ms, 5000);
    assert_eq!(c.intervals.dns_s, 7);
    c.validate().unwrap();
    let d = Config::from_toml("profile = 'detailed'").unwrap();
    assert_eq!(d.intervals.probe_ms, 500);
    d.validate().unwrap();
    assert!(Config::from_toml("profile = 'turbo'").is_err());
}

#[test]
fn target_addresses_are_ipv4_only() {
    let c = Config::from_toml("[targets]\ngateway = '192.0.2.1'\ninternet = ['203.0.113.1']").unwrap();
    c.validate().unwrap();
    assert_eq!(c.targets.gateway, Some([192, 0, 2, 1].into()));
    assert_eq!(c.targets.internet, vec![std::net::IpAddr::from([203, 0, 113, 1])]);
    for (key, line) in [
        ("gateway", "gateway = '2001:db8::1'"),
        ("isp_hop", "isp_hop = '2001:db8::1'"),
        ("internet", "internet = ['203.0.113.1', '2001:db8::1']"),
        ("dns_servers", "dns_servers = ['2001:db8::1']"),
    ] {
        let err = Config::from_toml(&format!("[targets]\n{line}")).unwrap().validate().unwrap_err().to_string();
        assert!(err.contains(&format!("targets.{key}: 2001:db8::1 is an IPv6 address")), "{key}: {err}");
    }
}

/// Task 0225: STUN is off by default; a server is IPv4 with a port.
#[test]
fn stun_servers_are_off_by_default_and_ipv4_only() {
    assert!(Config::from_toml("").unwrap().targets.stun.is_empty());
    let c = Config::from_toml("[targets]\nstun = ['192.0.2.7:3478']").unwrap();
    c.validate().unwrap();
    assert_eq!(c.targets.stun, vec![std::net::SocketAddr::from(([192, 0, 2, 7], 3478))]);
    for (line, want) in [
        ("stun = ['[2001:db8::1]:3478']", "targets.stun: [2001:db8::1]:3478 is an IPv6 address"),
        ("stun = ['192.0.2.7:0']", "targets.stun: 192.0.2.7:0 has port 0"),
    ] {
        let err = Config::from_toml(&format!("[targets]\n{line}")).unwrap().validate().unwrap_err().to_string();
        assert!(err.contains(want), "{line}: {err}");
    }
    assert!(Config::from_toml("[targets]\nstun = ['stun.example.net:3478']").is_err(), "a name is not an address");
}

fn ticks(t: &str) -> (u32, u32) {
    let c = Config::from_toml(t).unwrap();
    c.validate().unwrap();
    (c.classify.debounce_ticks, c.classify.window_ticks)
}

#[test]
fn classify_seconds_are_profile_independent() {
    // Same wall-clock debounce and window on every profile: ticks = seconds / tick.
    assert_eq!(ticks("profile = 'light'"), (1, 6)); // 3 s / 5 s = 0.6 -> 1
    assert_eq!(ticks(""), (3, 30));
    assert_eq!(ticks("profile = 'detailed'"), (6, 60));
    for (p, tick_s) in [("light", 5.0), ("standard", 1.0), ("detailed", 0.5)] {
        let (d, w) = ticks(&format!("profile = '{p}'\n[classify]\ndebounce_s = 10.0\nwindow_s = 60.0"));
        assert!((f64::from(d) * tick_s - 10.0).abs() <= tick_s / 2.0, "{p}");
        assert!((f64::from(w) * tick_s - 60.0).abs() <= tick_s / 2.0, "{p}");
    }
}

#[test]
fn classify_old_tick_fields_still_work_and_seconds_win() {
    // Old file: ticks kept as ticks, whatever the profile.
    assert_eq!(ticks("profile = 'light'\n[classify]\ndebounce = 4\nwindow = 20"), (4, 20));
    assert_eq!(ticks("profile = 'detailed'\n[classify]\ndebounce = 4\nwindow = 20"), (4, 20));
    // Seconds win over ticks, per field.
    assert_eq!(ticks("[classify]\ndebounce = 9\ndebounce_s = 2.0\nwindow = 20"), (2, 20));
    // Sub-tick values are raised to one tick.
    assert_eq!(ticks("[classify]\ndebounce_s = 0.1").0, 1);
}

#[test]
fn classify_bad_seconds_rejected() {
    for t in [
        "debounce_s = 0.0",
        "debounce_s = -1.0",
        "window_s = 0.0",
        "debounce_s = 601.0",
        "window_s = 3601.0",
        "debounce = 0",
        "debounce = 1001",
    ] {
        let c = Config::from_toml(&format!("[classify]\n{t}")).unwrap();
        assert!(c.validate().is_err(), "{t}");
    }
    // Old ticks that exceed the seconds bound at a slow probe interval.
    let c = Config::from_toml("profile = 'light'\n[classify]\nwindow = 3600").unwrap();
    assert!(c.validate().is_err());
}

#[test]
fn fs_e04_out_of_range_values_rejected() {
    for t in [
        "[speed]\nfirst_after_s = 100000000000000000",
        "[speed]\ninterval_min = 0",
        "[classify]\ndegraded_loss_pct = -1.0",
        "[classify]\nwindow = 4000000000",
        "[storage]\ncritical_free_bytes = 999999999999\nmin_free_bytes = 1",
        "[storage]\nqueue = 0",
        "[storage.retention]\nmax_bytes = 1048576",
        "[storage.retention]\nbundle_share_pct = 51",
        "[intervals]\nheartbeat_s = 0",
        "[web]\ntoken = 'short'",
        "[router]\ninterval_s = 2",
        "[router]\nupnp_url = 'https://192.168.0.1/igd.xml'",
        "[intervals]\nlan_s = 10",
        "[intervals]\nlan_s = 86401",
        "[alerts]\nmin_outage_s = 1",
        "[alerts]\nenabled = true",
        "[alerts]\nwebhook_url = 'ftp://127.0.0.1/hook'",
    ] {
        let c = Config::from_toml(t).unwrap();
        assert!(c.validate().is_err(), "{t}");
    }
    for t in [
        "[intervals]\nlan_s = 0",
        "[intervals]\nlan_s = 600",
        "[alerts]\nenabled = true\nwebhook_url = 'https://ntfy.example.com/lw'",
        "[storage.retention]\nmax_bytes = 335544320",
        "[storage.retention]\nmax_age_days = 30",
    ] {
        Config::from_toml(t).unwrap().validate().unwrap();
    }
}

#[test]
fn shipped_configs_are_valid() {
    for t in [include_str!("../../../../examples/linkwatch.toml"), include_str!("../../../../packaging/linkwatch.toml")] {
        Config::from_toml(t).unwrap().validate().unwrap();
    }
}

#[test]
fn speed_defaults_are_light() {
    let sp = Speed::default();
    assert_eq!(sp.max_bytes, 50 * 1024 * 1024);
    assert_eq!(sp.interval_min, 360);
    assert_eq!(sp.peak_interval_min, sp.interval_min);
    // 4 tests per day, 50 MiB each, per interface.
    assert!(24 * 60 / sp.interval_min * sp.max_bytes <= 200 * 1024 * 1024);
}

#[test]
fn advisor_accept_parses_and_rejects_unknown_code() {
    let c = Config::from_toml("[advisor]\naccept = [\"no_wired_path\", \"vpn_active\"]").unwrap();
    c.validate().unwrap();
    assert_eq!(c.advisor.accept.len(), 2);
    for bad in ["[advisor]\naccept = [\"typo\"]", "[advisor]\naccept = [\"icmp_permission\"]"] {
        assert!(Config::from_toml(bad).unwrap().validate().is_err(), "{bad}");
    }
    assert!(toml::from_str::<Config>("[advisor]\nnope = 1").is_err());
}

#[test]
fn unknown_field_rejected() {
    assert!(toml::from_str::<Config>("nope = 1").is_err());
}

#[test]
fn interfaces_parse() {
    let c: Config = toml::from_str("[[interfaces]]\nname='wlo1'\nrole='wifi'\n[[interfaces]]\nname='enp1s0'\n").unwrap();
    assert_eq!(c.interfaces.len(), 2);
    assert_eq!(c.interfaces[0].role, Some(IfaceRole::Wifi));
}

/// Task 0224: the public DNS class is `[targets] dns_servers`, else the defaults.
#[test]
fn the_public_dns_class_is_the_configured_servers_else_the_defaults() {
    assert_eq!(Targets::default().public_dns(), DEFAULT_PUBLIC_DNS.to_vec());
    let c = Config::from_toml("[targets]\ndns_servers = ['192.0.2.53']").unwrap();
    assert_eq!(c.targets.public_dns(), vec![std::net::IpAddr::from([192, 0, 2, 53])]);
}
