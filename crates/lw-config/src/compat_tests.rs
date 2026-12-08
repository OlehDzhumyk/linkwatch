//! The 1.0 promise for the config file (docs/RELEASE-1.0.md C4): keys and enum values change
//! only by adding. `testdata/compat/config-keys.txt` lists every key a user may have written; a
//! key or value that leaves that list breaks a user's file (the reader has `deny_unknown_fields`).
//!
//! The list comes from the reader itself: the error for an unknown key names every key of that
//! table, and the error for an unknown value names every value of that enum. So a new key is seen
//! even when it is an `Option` that nothing sets.

use super::*;
use lw_model::IfaceRole;
use std::collections::BTreeSet;
use std::net::Ipv4Addr;

const SNAPSHOT: &str = include_str!("../../../testdata/compat/config-keys.txt");
const PROBE: &str = "zz_compat_probe";

/// A config with every optional key set. `full_sets_every_key_the_reader_knows` keeps it complete,
/// so its file shows each key and its table structure.
fn full() -> Config {
    let mut c = Config::default();
    c.interfaces.push(IfaceConfig { name: "wlan0".into(), role: Some(IfaceRole::Wifi) });
    c.targets.gateway = Some(Ipv4Addr::new(192, 0, 2, 1).into());
    c.targets.isp_hop = Some(Ipv4Addr::new(198, 51, 100, 1).into());
    c.targets.internet = vec![Ipv4Addr::new(203, 0, 113, 1).into()];
    c.targets.dns_servers = vec![Ipv4Addr::new(192, 0, 2, 53).into()];
    c.targets.tcp = vec!["203.0.113.1:443".parse().unwrap()];
    c.classify.debounce_s = Some(3.0);
    c.classify.window_s = Some(30.0);
    c.classify.debounce = Some(3);
    c.classify.window = Some(30);
    c.web.listen = Some(super::LOCAL_LISTEN);
    c.web.token = Some("t".into());
    c.site = SiteRef { file: Some("site.toml".into()), point: Some("P1".into()), label: Some("L".into()) };
    c.router.upnp_url = Some("http://192.0.2.1/".into());
    c.router.nvd_api_key = Some("k".into());
    c.alerts.webhook_url = Some("https://example.com/".into());
    c.alerts.bearer_token = Some("b".into());
    c.advisor.accept = vec!["x".into()];
    c
}

/// The names in a serde "unknown field" or "unknown variant" error: "expected one of `a`, `b`",
/// "expected `a` or `b`", "expected `a`". Empty for any other error.
fn expected(err: &str) -> Vec<String> {
    let Some(tail) = err.split_once(", expected ").map(|(_, t)| t) else { return vec![] };
    tail.lines().next().unwrap_or("").split('`').skip(1).step_by(2).map(String::from).collect()
}

/// The TOML text that puts `body` into the table at `path` (`""`, `targets`, `interfaces[]`).
fn in_table(path: &str, body: &str) -> String {
    match path.strip_suffix("[]") {
        _ if path.is_empty() => format!("{body}\n"),
        Some(arr) => format!("[[{arr}]]\n{body}\nname = \"w\"\n"),
        None => format!("[{path}]\n{body}\n"),
    }
}

fn load_err(text: &str) -> String {
    toml::from_str::<Config>(text).err().map(|e| e.to_string()).unwrap_or_default()
}

/// Every key the reader accepts, as dotted paths, and every enum value as `key = "value"`.
/// `sample` (the file of `full()`) tells which keys are tables.
fn reader_keys(path: &str, sample: &toml::Value, out: &mut BTreeSet<String>) {
    let fields = expected(&load_err(&in_table(path, &format!("{PROBE} = 1"))));
    assert!(!fields.is_empty(), "the reader names no keys for table `{path}`");
    for k in fields {
        let key = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
        match sample.get(&k) {
            Some(t @ toml::Value::Table(_)) => reader_keys(&key, t, out),
            Some(toml::Value::Array(a)) if a.first().is_some_and(toml::Value::is_table) => {
                reader_keys(&format!("{key}[]"), &a[0], out);
            }
            _ => {
                let err = load_err(&in_table(path, &format!("{k} = \"{PROBE}\"")));
                if err.contains("unknown variant") {
                    out.extend(expected(&err).into_iter().map(|v| format!("{key} = \"{v}\"")));
                }
                out.insert(key);
            }
        }
    }
}

fn current() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    reader_keys("", &toml::Value::try_from(full()).unwrap(), &mut out);
    out
}

fn snapshot() -> BTreeSet<String> {
    SNAPSHOT.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect()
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
    // One file with every listed key (the file of `full()`), and one file per listed value.
    let text = toml::to_string(&full()).unwrap();
    let cfg: Config = toml::from_str(&text).unwrap();
    assert_eq!(cfg.targets.gateway, Some(Ipv4Addr::new(192, 0, 2, 1).into()));
    let mut in_file = BTreeSet::new();
    keys(&toml::Value::try_from(&cfg).unwrap(), "", &mut in_file);
    for line in snapshot() {
        match line.split_once(" = ") {
            None => assert!(in_file.contains(&line), "listed key `{line}` is not in the file of full(); set it there"),
            Some((key, value)) => {
                let (table, k) = key.rsplit_once('.').unwrap_or(("", key));
                let file = in_table(table, &format!("{k} = {value}"));
                assert!(toml::from_str::<Config>(&file).is_ok(), "listed value does not load: {line}\n{}", load_err(&file));
            }
        }
    }
}

#[test]
fn full_sets_every_key_the_reader_knows() {
    // Else a new `Option` key is missing from the file above and from the table structure.
    let mut in_file = BTreeSet::new();
    keys(&toml::Value::try_from(full()).unwrap(), "", &mut in_file);
    let missing: Vec<_> = current().into_iter().filter(|k| !k.contains(" = ") && !in_file.contains(k)).collect();
    assert!(missing.is_empty(), "set these keys in full() in crates/lw-config/src/compat_tests.rs: {missing:#?}");
}
