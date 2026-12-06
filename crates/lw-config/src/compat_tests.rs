//! The 1.0 promise for the config file (docs/RELEASE-1.0.md C4): keys and enum values change
//! only by adding. `testdata/compat/config-keys.txt` lists every key a user may have written; a
//! key or value that leaves that list breaks a user's file (the reader has `deny_unknown_fields`).

use super::*;
use lw_model::IfaceRole;
use std::collections::BTreeSet;
use std::net::Ipv4Addr;

const SNAPSHOT: &str = include_str!("../../../testdata/compat/config-keys.txt");

/// A config with every optional key set, so that each key appears when serialized.
/// A removed or renamed field fails to compile here; then the snapshot test names the key.
fn full() -> Config {
    let mut c = Config::default();
    c.interfaces.push(IfaceConfig { name: "wlan0".into(), role: Some(IfaceRole::Wifi) });
    c.targets.gateway = Some(Ipv4Addr::new(192, 0, 2, 1));
    c.targets.isp_hop = Some(Ipv4Addr::new(198, 51, 100, 1));
    c.targets.internet = vec![Ipv4Addr::new(203, 0, 113, 1)];
    c.targets.dns_servers = vec![Ipv4Addr::new(192, 0, 2, 53)];
    c.targets.tcp = vec!["203.0.113.1:443".parse().unwrap()];
    c.classify.debounce_s = Some(3.0);
    c.classify.window_s = Some(30.0);
    c.classify.debounce = Some(3);
    c.classify.window = Some(30);
    c.web.token = Some("t".into());
    c.site = SiteRef { file: Some("site.toml".into()), point: Some("P1".into()), label: Some("L".into()) };
    c.router.upnp_url = Some("http://192.0.2.1/".into());
    c.router.nvd_api_key = Some("k".into());
    c.alerts.webhook_url = Some("https://example.com/".into());
    c.alerts.bearer_token = Some("b".into());
    c.advisor.accept = vec!["x".into()];
    c
}

/// Dotted key paths of a TOML value; an array of tables is `name[]`.
fn keys(v: &toml::Value, prefix: &str, out: &mut BTreeSet<String>) {
    let toml::Value::Table(t) = v else { return };
    for (k, x) in t {
        let path = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
        match x {
            toml::Value::Table(_) => keys(x, &path, out),
            toml::Value::Array(a) if a.first().is_some_and(toml::Value::is_table) => {
                a.iter().for_each(|e| keys(e, &format!("{path}[]"), out));
            }
            _ => {
                out.insert(path);
            }
        }
    }
}

/// Enum values a user may write, as `key = "value"`. A removed variant fails to compile here.
fn enum_values() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut add = |key: &str, v: toml::Value| {
        out.insert(format!("{key} = {v}"));
    };
    for p in [Profile::Light, Profile::Standard, Profile::Detailed] {
        add("profile", toml::Value::try_from(p).unwrap());
    }
    for r in [IfaceRole::Wifi, IfaceRole::Ethernet, IfaceRole::Other] {
        add("interfaces[].role", toml::Value::try_from(r).unwrap());
    }
    for v in [ViewAccess::Token, ViewAccess::Open] {
        add("web.view", toml::Value::try_from(v).unwrap());
    }
    out
}

fn current() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    keys(&toml::Value::try_from(full()).unwrap(), "", &mut out);
    out.extend(enum_values());
    out
}

fn snapshot() -> BTreeSet<String> {
    SNAPSHOT.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect()
}

#[test]
fn config_keys_and_values_change_only_by_adding() {
    let (now, then) = (current(), snapshot());
    let gone: Vec<_> = then.difference(&now).collect();
    assert!(
        gone.is_empty(),
        "config keys or values left the 1.0 list; a user's file with them no longer loads. \
         Keep them: a rename or removal breaks the 1.0 promise and needs an owner decision: {gone:#?}"
    );
    let new: Vec<_> = now.difference(&then).collect();
    assert!(new.is_empty(), "new config keys or values: add these lines to testdata/compat/config-keys.txt: {new:#?}");
}

#[test]
fn every_listed_key_loads_from_a_file() {
    // The list is what users write: a file with every key and value of the list must load.
    let text = toml::to_string(&full()).unwrap();
    let cfg: Config = toml::from_str(&text).unwrap();
    assert_eq!(cfg.targets.gateway, Some(Ipv4Addr::new(192, 0, 2, 1)));
}
