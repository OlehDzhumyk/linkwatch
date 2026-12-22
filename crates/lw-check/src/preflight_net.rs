//! Network checks of `check`: ICMP permission, interfaces with a real probe, a live path, ARP in one
//! subnet.

use crate::text::Phrase;
use crate::text::net as t;
use crate::{Level, Line, item, net, read_trim};
use lw_config::{Config, DEFAULT_PUBLIC_DNS};
use lw_model::{IfaceRole, LinkState, ProbeResult, as_v4};
use std::net::{IpAddr, Ipv4Addr};

/// Unprivileged ICMP.
pub(crate) fn icmp_permission(out: &mut Vec<Line>) {
    match net::ping_group() {
        Some((r, gid, root)) => {
            let mut it = r.split_whitespace().filter_map(|x| x.parse::<u64>().ok());
            let (lo, hi) = (it.next().unwrap_or(1), it.next().unwrap_or(0));
            let ok = (lo..=hi).contains(&u64::from(gid)) || root;
            out.push(
                item(
                    if ok { Level::Ok } else { Level::Fail },
                    t::ICMP_NAME.p(),
                    t::ICMP_DETAIL.arg("range", &r).arg("gid", gid),
                    (!ok).then(|| t::ICMP_FIX.p()),
                )
                .code("icmp_permission"),
            );
        }
        None => out.push(item(Level::Warn, t::ICMP_NAME.p(), t::ICMP_UNREADABLE.p(), None)),
    }
}

/// What the interface checks found for the later checks.
pub(crate) struct IfaceScan {
    /// The interface and its masked IPv4 network.
    pub(crate) subnets: Vec<(String, u32)>,
    /// The gateway of the first interface that has one.
    pub(crate) first_gw: Option<Ipv4Addr>,
    /// A path has an address and a reply from its gateway or from an internet target.
    live: bool,
}

/// Interfaces, links, a real probe on each.
pub(crate) async fn interfaces(cfg: &Config, ifaces: &[(String, IfaceRole)], out: &mut Vec<Line>) -> IfaceScan {
    let mut scan = IfaceScan { subnets: Vec::new(), first_gw: None, live: false };
    for (name, role) in ifaces {
        let label = t::IFACE_NAME.arg("iface", name).arg("role", format!("{role:?}"));
        let Some(l) = net::link(name) else {
            // Not "not present": only a reply from the internet can say that the path is live.
            out.push(item(Level::Warn, label, t::IFACE_UNREAD.p(), None));
            scan.live = scan.live || internet_answers(cfg, name).await;
            continue;
        };
        let ip = match address(name, label.clone(), *role, &l) {
            Ok(ip) => ip,
            Err(line) => {
                out.push(*line);
                continue;
            }
        };
        if let (Some(p), true) = (l.prefix_len, true) {
            scan.subnets.push((name.clone(), u32::from(ip) & (u32::MAX.checked_shl(32 - p as u32).unwrap_or(0))));
        }
        let answered = match probed_gateway(cfg, &l) {
            Some(gw) => {
                if scan.first_gw.is_none() {
                    scan.first_gw = Some(gw);
                }
                let r = net::ping(name, gw.into()).await;
                let answered = r.ok;
                let line = gateway_line(out, name, label, ip, gw, r);
                out.push(line);
                let route = route_line(out, name, l.gateway, gw).await;
                out.extend(route);
                answered
            }
            None => {
                out.push(no_route_line(name, label, ip));
                false
            }
        };
        scan.live = scan.live || answered || internet_answers(cfg, name).await;
    }
    let dead = no_live_path(scan.live, out);
    out.extend(dead);
    scan
}

/// The gateway that the run probes on this path: `[targets] gateway`, else the default route.
fn probed_gateway(cfg: &Config, l: &LinkState) -> Option<Ipv4Addr> {
    cfg.targets.gateway.and_then(as_v4).or(l.gateway)
}

fn no_route_line(name: &str, label: Phrase, ip: Ipv4Addr) -> Line {
    let fix = t::IFACE_NO_ROUTE_FIX.arg("iface", name);
    item(Level::Warn, label, t::IFACE_NO_ROUTE.arg("ip", ip), Some(fix)).code("no_default_route")
}

/// The default route of the interface, when `[targets] gateway` replaces it in the probes: a dead
/// one still breaks the path to the internet, so it still shows.
async fn route_line(earlier: &[Line], name: &str, route: Option<Ipv4Addr>, probed: Ipv4Addr) -> Option<Line> {
    let route = route.filter(|r| *r != probed)?;
    let r = net::ping(name, route.into()).await;
    if r.ok {
        return None;
    }
    let err = r.err.unwrap_or_default();
    let detail = t::ROUTE_DETAIL.arg("route", route).arg("err", &err);
    let mut line = silent_gateway(earlier, name, t::ROUTE_NAME.arg("iface", name), detail, &err);
    line.set_fix(t::ROUTE_FIX.arg("iface", name).arg("route", route).arg("probed", probed));
    Some(line)
}

/// One reply from an internet target through this path: a router can ignore ping and still carry
/// the traffic.
async fn internet_answers(cfg: &Config, name: &str) -> bool {
    let mut targets: Vec<IpAddr> = cfg.targets.internet.iter().copied().filter(IpAddr::is_ipv4).collect();
    if targets.is_empty() {
        targets = DEFAULT_PUBLIC_DNS.to_vec();
    }
    for to in targets {
        if net::ping(name, to).await.ok {
            return true;
        }
    }
    false
}

/// Nothing is measured without a live path. `lines` holds the ICMP permission line: a failed
/// permission check is the cause by itself and adds no second line.
fn no_live_path(live: bool, lines: &[Line]) -> Option<Line> {
    (!live && !icmp_denied(lines))
        .then(|| item(Level::Fail, t::LIVE_NAME.p(), t::LIVE_NONE.p(), Some(t::LIVE_FIX.p())).code("no_live_path"))
}

fn icmp_denied(lines: &[Line]) -> bool {
    lines.iter().any(|i| i.code == "icmp_permission" && i.level == Level::Fail)
}

/// The address of the path, or the line that says why the path has none.
fn address(name: &str, label: Phrase, role: IfaceRole, l: &LinkState) -> Result<Ipv4Addr, Box<Line>> {
    if !l.present {
        let fix = t::IFACE_MISSING_FIX.arg("iface", name);
        return Err(Box::new(item(Level::Fail, label, t::IFACE_MISSING.p(), Some(fix)).code("iface_missing")));
    }
    if !l.carrier {
        let fix = if role == IfaceRole::Wifi { &t::IFACE_NO_CARRIER_WIFI_FIX } else { &t::IFACE_NO_CARRIER_WIRED_FIX };
        return Err(Box::new(item(Level::Warn, label, t::IFACE_NO_CARRIER.p(), Some(fix.p()))));
    }
    l.ipv4.ok_or_else(|| {
        let fix = t::IFACE_NO_IPV4_FIX.arg("iface", name);
        Box::new(item(Level::Fail, label, t::IFACE_NO_IPV4.p(), Some(fix)).code("iface_no_ipv4"))
    })
}

/// The line of the one ping to the gateway.
fn gateway_line(earlier: &[Line], name: &str, label: Phrase, ip: Ipv4Addr, gw: Ipv4Addr, r: ProbeResult) -> Line {
    if r.ok {
        let ms = format!("{:.1}", r.rtt_ms.unwrap_or(0.0));
        return item(Level::Ok, label, t::GATEWAY_OK.arg("ip", ip).arg("gw", gw).arg("ms", ms), None);
    }
    let err = r.err.unwrap_or_default();
    silent_gateway(earlier, name, label, t::GATEWAY_ERR.arg("ip", ip).arg("gw", gw).arg("err", &err), &err)
}

/// A gateway that does not answer, for `check` and for the path proof of `check --deep`: one code,
/// and one fix text per interface. `earlier` holds the ICMP permission line: when that failed, no
/// ping can work, and its code alone says so.
pub(crate) fn silent_gateway(earlier: &[Line], name: &str, label: Phrase, detail: Phrase, err: &str) -> Line {
    let fix = t::GATEWAY_SILENT_FIX.arg("iface", name);
    let line = item(Level::Fail, label, detail, Some(fix));
    if err == "permission" && icmp_denied(earlier) { line } else { line.code("gateway_silent") }
}

/// Two interfaces in one subnet: ARP flux would mix up the paths. Returns whether they share one.
pub(crate) fn arp_same_subnet(subnets: &[(String, u32)], out: &mut Vec<Line>) -> bool {
    #[cfg(test)]
    use fake_arp::read_trim;
    let mut same = false;
    for i in 0..subnets.len() {
        for j in i + 1..subnets.len() {
            same |= subnets[i].1 == subnets[j].1;
        }
    }
    if same {
        let ai = read_trim("/proc/sys/net/ipv4/conf/all/arp_ignore").unwrap_or_default();
        let aa = read_trim("/proc/sys/net/ipv4/conf/all/arp_announce").unwrap_or_default();
        let ok = ai == "1" && aa == "2";
        out.push(
            item(
                if ok { Level::Ok } else { Level::Fail },
                t::ARP_NAME.p(),
                t::ARP_DETAIL.arg("ignore", &ai).arg("announce", &aa),
                (!ok).then(|| t::ARP_FIX.p()),
            )
            .code("path_isolation"),
        );
    }
    same
}

/// The sysctl values of a test. A test that sets them makes `arp_same_subnet` read no host file.
#[cfg(test)]
pub(crate) mod fake_arp {
    use std::cell::Cell;

    thread_local! {
        /// `conf/all/arp_ignore` and `conf/all/arp_announce`.
        pub(crate) static VALUES: Cell<Option<(&'static str, &'static str)>> = const { Cell::new(None) };
    }

    pub(super) fn read_trim(path: &str) -> Option<String> {
        let Some((ignore, announce)) = VALUES.get() else { return super::read_trim(path) };
        match path {
            "/proc/sys/net/ipv4/conf/all/arp_ignore" => Some(ignore.into()),
            "/proc/sys/net/ipv4/conf/all/arp_announce" => Some(announce.into()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::readiness::{ReadyLevel, assess};

    const IP: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 10);
    const GW: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);

    /// The line of a Wi-Fi path that has no address.
    fn label(name: &str, role: &str) -> Phrase {
        t::IFACE_NAME.arg("iface", name).arg("role", role)
    }

    fn dead(name: &str, present: bool, carrier: bool) -> Line {
        let link = LinkState { present, carrier, ..Default::default() };
        *address(name, label(name, "Wifi"), IfaceRole::Wifi, &link).expect_err("the path has no address")
    }

    fn ping(earlier: &[Line], r: ProbeResult) -> Line {
        gateway_line(earlier, "wlan9", label("wlan9", "Wifi"), IP, GW, r)
    }

    fn no_route(name: &str) -> Line {
        no_route_line(name, label(name, "Wifi"), IP)
    }

    /// The lines after a failed ICMP permission check, as `check` has them.
    fn no_permission() -> Vec<Line> {
        let mut items = vec![crate::plain(Level::Fail, "icmp permission", "gid 999", None).code("icmp_permission")];
        items.push(ping(&items, ProbeResult::fail("permission")));
        items
    }

    #[test]
    fn a_dead_path_changes_the_readiness_level() {
        use ReadyLevel::{Go, GoWithCaveats, NoGo};
        let silent = || ping(&[], ProbeResult::fail("timeout"));
        let fine = || ping(&[], ProbeResult::ok(1.0));
        // (case, lines of `check`, readiness level, codes of the readiness items)
        let rows: [(&str, Vec<Line>, ReadyLevel, &[&str]); 12] = [
            ("not present", vec![dead("wlan9", false, false)], NoGo, &["no_live_path", "iface_missing"]),
            ("no IPv4 address", vec![dead("wlan9", true, true)], NoGo, &["no_live_path", "iface_no_ipv4"]),
            ("gateway silent", vec![silent()], NoGo, &["no_live_path", "gateway_silent"]),
            // A firewall also gives "permission" while the ICMP permission is good.
            ("send refused", vec![ping(&[], ProbeResult::fail("permission"))], NoGo, &["no_live_path", "gateway_silent"]),
            ("no default route", vec![no_route("wlan9")], NoGo, &["no_live_path", "no_default_route"]),
            ("Wi-Fi without carrier", vec![dead("wlan9", true, false)], NoGo, &["no_live_path"]),
            ("no ICMP permission", no_permission(), NoGo, &["icmp_permission"]),
            ("one fine, one missing", vec![fine(), dead("wlan8", false, false)], GoWithCaveats, &["iface_missing"]),
            ("one fine, one silent", vec![fine(), silent()], GoWithCaveats, &["gateway_silent"]),
            ("one fine, one without route", vec![fine(), no_route("wlan8")], GoWithCaveats, &["no_default_route"]),
            ("one fine, one without carrier", vec![fine(), dead("wlan8", true, false)], Go, &[]),
            (
                "two missing",
                vec![dead("wlan8", false, false), dead("wlan9", false, false)],
                NoGo,
                &["no_live_path", "iface_missing", "iface_missing"],
            ),
        ];
        for (case, mut lines, level, codes) in rows {
            let answered = lines.iter().any(|i| i.name.starts_with("iface ") && i.level == Level::Ok);
            let live = no_live_path(answered, &lines);
            lines.extend(live);
            let ready = assess(&lines, &Config::default());
            let got: Vec<&str> = ready.top.iter().chain(&ready.items).map(|i| i.code).collect();
            assert_eq!((ready.level, got.as_slice()), (level, codes), "{case}");
        }
    }

    /// Task 0479: a line with a number (ms) and an interface name, in each language.
    #[test]
    fn the_gateway_line_has_its_numbers_in_each_language() {
        let line = ping(&[], ProbeResult::ok(1.5));
        let en = line.localized(crate::Lang::En);
        assert_eq!((en.name.as_str(), en.detail.as_str()), ("iface wlan9 (Wifi)", "192.0.2.10, gateway 192.0.2.1: 1.5 ms"));
        let uk = line.localized(crate::Lang::Uk);
        assert_eq!((uk.name.as_str(), uk.detail.as_str()), ("інтерфейс wlan9 (Wifi)", "192.0.2.10, шлюз 192.0.2.1: 1.5 мс"));
        let gone = dead("wlan9", true, true).localized(crate::Lang::Uk);
        assert_eq!((gone.detail.as_str(), gone.fix.as_deref()), ("немає адреси IPv4", Some("увімкніть DHCP на wlan9")));
    }

    /// The path that `check` judges is the one that the run probes.
    #[test]
    fn the_configured_gateway_wins_over_the_default_route() {
        let routed = LinkState { gateway: Some(IP), ..Default::default() };
        let mut cfg = Config::default();
        assert_eq!(probed_gateway(&cfg, &routed), Some(IP));
        cfg.targets.gateway = Some(GW.into());
        assert_eq!(probed_gateway(&cfg, &routed), Some(GW));
    }

    /// Task 0449: an Ethernet line keeps its own code; `no_wired_path` only for the line without one.
    #[test]
    fn an_ethernet_line_keeps_its_own_code() {
        let eth = |present, carrier| {
            let link = LinkState { present, carrier, ..Default::default() };
            *address("eth9", label("eth9", "Ethernet"), IfaceRole::Ethernet, &link).expect_err("no address")
        };
        let ping = |earlier: &[Line], r| gateway_line(earlier, "eth9", label("eth9", "Ethernet"), IP, GW, r);
        let fine = || ping(&[], ProbeResult::ok(1.0));
        let mut denied = vec![crate::plain(Level::Fail, "icmp permission", "gid 999", None).code("icmp_permission")];
        denied.push(ping(&denied, ProbeResult::fail("permission")));
        // (case, lines of `check`, codes of the readiness items)
        let rows: [(&str, Vec<Line>, &[&str]); 7] = [
            ("no IPv4 address", vec![eth(true, true)], &["iface_no_ipv4"]),
            ("not present", vec![eth(false, false)], &["iface_missing"]),
            ("gateway silent", vec![ping(&[], ProbeResult::fail("timeout"))], &["gateway_silent"]),
            ("no carrier", vec![eth(true, false)], &["no_wired_path"]),
            ("one cable fine, one unplugged", vec![fine(), eth(true, false)], &[]),
            ("cable fine, Wi-Fi absent", vec![fine(), dead("wlan9", false, false)], &["iface_missing"]),
            ("no ICMP permission", denied, &["icmp_permission"]),
        ];
        for (case, mut lines, codes) in rows {
            crate::preflight_local::wired_path(&[("eth9".into(), IfaceRole::Ethernet)], &mut lines);
            let ready = assess(&lines, &Config::default());
            let got: Vec<&str> = ready.top.iter().chain(&ready.items).map(|i| i.code).collect();
            assert_eq!(got.as_slice(), codes, "{case}");
        }
    }

    /// The readiness block shows the fix, not the line name: the fix says which interface.
    #[test]
    fn the_fix_of_a_dead_path_names_the_interface_and_can_be_accepted() {
        let silent = ping(&[], ProbeResult::fail("timeout"));
        let rows = [dead("wlan9", false, false), dead("wlan9", true, true), silent, no_route("wlan9")];
        for line in rows {
            let lines = [line];
            let top = assess(&lines, &Config::default()).top.expect("a readiness item");
            assert!(top.fix.contains("wlan9") && !top.blocking, "{}", top.fix);
            let mut cfg = Config::default();
            cfg.advisor.accept = vec![top.code.into()];
            assert_eq!(assess(&lines, &cfg).level, ReadyLevel::Go, "{}", top.code);
        }
    }
}
