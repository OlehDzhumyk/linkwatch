//! Readiness advisor (docs/ADVISOR.md): turns `check` items into "what spoils which conclusion".
//!
//! Rules: an item exists only when it changes a conclusion (`spoils`); it carries its evidence and
//! threshold; there is one top action; accepted risks are silent.

use super::{Item, Level};
use lw_config::{Config, RULES};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadyLevel {
    Go,
    GoWithCaveats,
    NoGo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyItem {
    pub code: &'static str,
    /// The question this condition spoils.
    pub spoils: &'static str,
    /// What was measured, with the threshold.
    pub evidence: String,
    pub fix: String,
    pub blocking: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readiness {
    pub level: ReadyLevel,
    /// The one action to do first (the first blocker, else the most damaging caveat).
    pub top: Option<ReadyItem>,
    /// All other items, in priority order. `top` is not repeated here.
    pub items: Vec<ReadyItem>,
}

pub fn assess(items: &[Item], cfg: &Config) -> Readiness {
    let mut found: Vec<(usize, ReadyItem)> = Vec::new();
    for it in items {
        // An INFO line tells a fact (a path down, a MAC not read yet): it changes no conclusion.
        if matches!(it.level, Level::Ok | Level::Info) || it.code.is_empty() {
            continue;
        }
        let Some((pos, r)) = RULES.iter().enumerate().find(|(_, r)| r.code == it.code) else { continue };
        // Blocking rules only block when the check really failed.
        let blocking = r.blocking && it.level == Level::Fail;
        if !blocking && cfg.advisor.accept.iter().any(|a| a == r.code) {
            continue;
        }
        let ready = ReadyItem {
            code: r.code,
            spoils: r.spoils,
            evidence: format!("{} (threshold: {})", it.detail, r.threshold),
            fix: it.fix.clone().unwrap_or_else(|| "see docs/ADVISOR.md".into()),
            blocking,
        };
        if found.iter().any(|(_, f)| repeats(f, &ready)) {
            continue;
        }
        found.push((pos, ready));
    }
    found.sort_by_key(|(pos, i)| (!i.blocking, *pos));
    let mut list: Vec<ReadyItem> = found.into_iter().map(|(_, i)| i).collect();
    let level = if list.iter().any(|i| i.blocking) {
        ReadyLevel::NoGo
    } else if list.is_empty() {
        ReadyLevel::Go
    } else {
        ReadyLevel::GoWithCaveats
    };
    let top = if list.is_empty() { None } else { Some(list.remove(0)) };
    Readiness { level, top, items: list }
}

/// A repeat has the same fix too: two interfaces can have the same evidence. A silent gateway is
/// one fault also when `check --deep` measures it again with other evidence (its fix names the
/// interface).
fn repeats(first: &ReadyItem, next: &ReadyItem) -> bool {
    first.code == next.code && first.fix == next.fix && (first.evidence == next.evidence || next.code == "gateway_silent")
}

/// Prints the readiness block after the check lines.
pub fn print(r: &Readiness) {
    println!();
    let word = match r.level {
        ReadyLevel::Go => "GO: nothing found that spoils a conclusion",
        ReadyLevel::GoWithCaveats => "GO WITH CAVEATS: the run works, some conclusions will be weaker",
        ReadyLevel::NoGo => "NO-GO: fix the blocking item before the run",
    };
    println!("readiness: {word}");
    let Some(top) = &r.top else { return };
    println!("  top action: {}", top.fix);
    println!("    [{}] spoils: {}", top.code, top.spoils);
    println!("    evidence: {}", top.evidence);
    if !r.items.is_empty() {
        println!("  also:");
        for i in &r.items {
            println!("    - [{}] spoils: {}", i.code, i.spoils);
            println!("      evidence: {}", i.evidence);
            println!("      fix: {}", i.fix);
        }
    }
    println!("  accept a risk with [advisor] accept = [\"<code>\"] in the config.");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item;

    fn cfg(accept: &[&str]) -> Config {
        let mut c = Config::default();
        c.advisor.accept = accept.iter().map(|s| s.to_string()).collect();
        c
    }

    #[test]
    fn all_ok_is_go() {
        let items = vec![item(Level::Ok, "clock", "NTP synchronized", None).code("clock_unsynced"), item(Level::Ok, "x", "y", None)];
        let r = assess(&items, &cfg(&[]));
        assert_eq!(r.level, ReadyLevel::Go);
        assert!(r.top.is_none() && r.items.is_empty());
    }

    #[test]
    fn caveats_order_and_top() {
        let items = vec![
            item(Level::Warn, "wifi power_save wlo1", "power_save is ON", Some("iw off")).code("wifi_power_save"),
            item(Level::Warn, "wired path", "no Ethernet interface is monitored", Some("plug cable")).code("no_wired_path"),
            item(Level::Warn, "other", "no code", None),
        ];
        let r = assess(&items, &cfg(&[]));
        assert_eq!(r.level, ReadyLevel::GoWithCaveats);
        let top = r.top.unwrap();
        assert_eq!(top.code, "no_wired_path");
        assert!(top.spoils.contains("Wi-Fi vs router/ISP"));
        assert!(top.evidence.contains("threshold:"));
        assert_eq!(r.items.len(), 1);
        assert_eq!(r.items[0].code, "wifi_power_save");
    }

    #[test]
    fn blocking_wins_and_cannot_be_accepted() {
        let items = vec![
            item(Level::Warn, "wired path", "none", None).code("no_wired_path"),
            item(Level::Fail, "icmp permission", "gid 1000", Some("sysctl")).code("icmp_permission"),
        ];
        let r = assess(&items, &cfg(&["icmp_permission"]));
        assert_eq!(r.level, ReadyLevel::NoGo);
        assert_eq!(r.top.as_ref().unwrap().code, "icmp_permission");
        assert!(r.top.unwrap().blocking);
    }

    #[test]
    fn accepted_risk_is_silent() {
        let items = vec![item(Level::Warn, "wired path", "none", None).code("no_wired_path")];
        let r = assess(&items, &cfg(&["no_wired_path"]));
        assert_eq!(r.level, ReadyLevel::Go);
        assert!(r.top.is_none());
    }

    /// Two interfaces with the same fault have the same evidence: the fix tells them apart.
    #[test]
    fn one_item_per_interface_and_none_twice() {
        let save = |iface: &str| {
            let fix = format!("iw dev {iface} set power_save off");
            item(Level::Warn, format!("wifi power_save {iface}"), "power_save is ON", Some(&fix)).code("wifi_power_save")
        };
        let r = assess(&[save("wlan8"), save("wlan9"), save("wlan9")], &cfg(&[]));
        let fixes: Vec<&str> = r.top.iter().chain(&r.items).map(|i| i.fix.as_str()).collect();
        assert_eq!(fixes, ["iw dev wlan8 set power_save off", "iw dev wlan9 set power_save off"]);
    }

    /// `check` and the path proof of `--deep` see one silent router: one item, with the first evidence.
    #[test]
    fn a_silent_gateway_is_one_item_per_interface() {
        let silent =
            |iface: &str, detail: &str| crate::preflight_net::silent_gateway(&[], iface, format!("line {iface}"), detail.into(), "timeout");
        let lines = [silent("wlan8", "gateway: timeout"), silent("wlan8", "0/5 replies"), silent("wlan9", "0/5 replies")];
        let r = assess(&lines, &cfg(&[]));
        let got: Vec<&str> = r.top.iter().chain(&r.items).map(|i| i.evidence.split(" (").next().unwrap_or("")).collect();
        assert_eq!(got, ["gateway: timeout", "0/5 replies"]);
    }

    #[test]
    fn warn_on_blocking_rule_is_not_blocking() {
        let items = vec![item(Level::Warn, "icmp permission", "cannot read ping_group_range", None).code("icmp_permission")];
        assert_eq!(assess(&items, &cfg(&[])).level, ReadyLevel::GoWithCaveats);
    }

    /// Task 0458 with the real Wi-Fi check: a radio that the OS has not joined is a caveat and the top action. A blocker
    /// found with it stays on top; an accepted risk is silent. The advice holds placeholders only.
    #[tokio::test]
    async fn a_wifi_path_that_is_not_joined_is_the_top_action_unless_a_blocker_is_found() {
        use crate::preflight_wifi::{FAKE_RADIO, FakeRadio, wifi_checks};
        let wlan9 = [("wlan9".to_string(), lw_model::IfaceRole::Wifi)];
        let scope = FAKE_RADIO.scope(FakeRadio::not_joined(), async {
            let mut out = Vec::new();
            wifi_checks(&wlan9, &mut out);
            out
        });
        let mut items = scope.await;
        let alone = assess(&items, &cfg(&[]));
        let top = alone.top.expect("the advice is the top action");
        assert_eq!((alone.level, top.code, top.blocking), (ReadyLevel::GoWithCaveats, "wifi_not_connected", false));
        assert!(
            top.fix.contains(r#"nmcli device wifi connect "<network>" --ask"#) && top.fix.contains(r#"password: "<password>""#),
            "{}",
            top.fix
        );
        assert_eq!(assess(&items, &cfg(&["wifi_not_connected"])).level, ReadyLevel::Go);

        items.push(item(Level::Fail, "icmp permission", "gid 1000", Some("sysctl")).code("icmp_permission"));
        let both = assess(&items, &cfg(&[]));
        let codes: Vec<&str> = both.top.iter().chain(&both.items).map(|i| i.code).collect();
        assert_eq!((both.level, codes), (ReadyLevel::NoGo, vec!["icmp_permission", "wifi_not_connected"]));
    }
}
