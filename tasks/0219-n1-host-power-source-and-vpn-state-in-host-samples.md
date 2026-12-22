---
id: 0219
title: N1: host power source, power profile and VPN state in host samples (H12, M7)
status: done
priority: p2
size: m
depends: 
branch:
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "observer host".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
H12 (power cable out) and M7 (VPN) are not built. M7 is "not implemented: no VPN signal in the data".

1. **Feasibility.** Possible, no router access. Limits: a Raspberry Pi has no
   `/sys/class/power_supply`; there the undervoltage flag stays the only power signal. A desktop
   PC shows only `Mains` or nothing. A VPN that changes routes without a tunnel interface (a
   policy route to a physical interface) is not seen.
2. **How.**
   - Power: `/sys/class/power_supply/*/type` (`Mains`, `Battery`, `USB`), `online` (Mains, USB),
     `status` (Battery). Profile: `/sys/firmware/acpi/platform_profile` when it exists.
   - VPN: interfaces in `/sys/class/net` with `type` 65534 (`ARPHRD_NONE`: `wg*`, `tun*`) or 512
     (`ARPHRD_PPP`), or a name prefix `tailscale`, `wg`, `tun`, `utun`; plus "the default route
     uses a tunnel" from `/proc/net/route`. The same rule as `check` (`crates/lw-check/src/host.rs`);
     move it to `lw-sense` so one rule serves both.
   - Code: new files `crates/lw-sense/src/power.rs` and `crates/lw-sense/src/tunnel.rs` (parser plus
     one read function each). `HostMonitor::sample` fills new optional fields
     `HostSample.on_battery`, `power_profile`, `tunnel_up` (renamed from `vpn_active`, round 3), `vpn_default_route`, and emits
     `HostAlert` `ac_power_lost` / `ac_power_back` / `vpn_up` / `vpn_down` on a change only.
     `crates/lw-sense/src/host.rs` is in the size baseline (605 lines): put no new logic there.
   - Core rule (`crates/lw-core/src/analyze/attribution/`): new weak suspect `PowerChange`, scope all
     paths, explains at most `POWER_CHANGE_MAX_S` = 30 s (engineering estimate: a power profile
     switch re-applies Wi-Fi power save and CPU limits within seconds) when the change is in
     `[start − 30 s, start + 5 s]`.
   - Masking (`stages/masking.rs`): session blind M7 (`BlindCause::Vpn` exists) on elements `isp`
     and `line` when `vpn_default_route` is true in at least 5 % of host samples.
   - Observer Trust (`stages/observer.rs`): `caution` reason `t_on_battery` when on battery in at
     least 10 % of host samples, `t_vpn` when a VPN carried the default route.
   - Capability: none (sysfs and procfs reads). Cost: about 10 small file reads per host sample
     (default every 30 s). No new thread, no new socket.
3. **Scenarios.**
   1. Laptop unplugged at night (H12). Setup: someone pulls the power cable at 02:00; the desktop
      power tool turns Wi-Fi power save on. Monitor: `ac_power_lost` at 02:00:00; a 2 s Wi-Fi drop
      at 02:00:02; power save reads true at 02:00:20; Ethernet stays fine. Rule: `PowerChange`
      (weak) explains 2 s; nothing contradicts. Result: `observer_likely`, confidence low.
      Surfaces: evidence `a_power_change` in the incident table (web, Markdown, support pack EN and
      UK), Observer Trust reason, advice "keep the monitor on mains power".
   2. Negative: house power cut. Setup: the laptop goes to battery and the router reboots. Monitor:
      `ac_power_lost` at t; both paths `lan_down` 90 s; router uptime goes back. Rule: the other
      failing path and `router_reboot` contradict a weak suspect. Result: `network_despite_host`,
      high, cause `router_reboot`. The power change is only an evidence line.
   3. Negative: Raspberry Pi. Monitor: `on_battery` is absent. Result: no suspect, no text about
      power on any surface. Old sessions give the same report (golden files do not change).
   4. VPN all night (M7). Setup: a WireGuard client carries the default route. Monitor:
      `vpn_default_route = true` in all host samples; 3 internet outages on both paths. Rule: M7
      blind on `isp`, `line`. Result: incidents stay network-caused, but the session limit says
      "probes went through a VPN: the provider and line cannot be judged"; the support pack readiness
      for the ISP ticket drops to `Low`.
   5. Negative: VPN interface up, default route on the physical interface (split tunnel). Result: no
      blind and no trust reason; `check` still warns as today.
4. **Test plan.** Parser tables over temp sysfs trees (Mains online 0 and 1, Battery only, USB-C,
   none; `wg0` with type 65534, `ppp0`, a normal `eth0`). Attribution table rows for scenarios 1-2
   in `attribution_tests.rs`; a masking row for scenarios 4-5. Fails on master: scenario 1 gives
   `network` (power save was read after the drop); scenario 4 gives no session blind.
5. **Core** (closes observer blind spots H12 and M7). Order: first of the N tasks; small, no
   dependency.

## Done when

- [x] `HostSample` has the four new optional fields; old sessions load unchanged; golden files do not change.
- [x] Host alerts fire on a change only; a parser table covers the sysfs cases above.
- Moved to 0600: Suspect `PowerChange` with a named limit and reason in `attribution/limits.rs`; table rows for scenarios 1-2 pass; scenario 1 fails on master.
- Moved to 0600: Session blind M7 from `vpn_default_route`; rows for scenarios 4-5; INCIDENT-ATTRIBUTION §10 M7 marked implemented.
- [x] One tunnel rule shared by `check` and the host sampler (no copy).
- Moved to 0600: Every surface: evidence and trust `Msg` codes, advice item, Markdown, support pack EN and natural UK, `locale_en.ts` and `locale_uk.ts`, ts-rs bindings, `dist`; HOST-ISOLATION H12 marked done; CHANGELOG `Unreleased`.

## How to check

`TARGET_VOLUME=lw-target-0219 scripts/ci.sh --docker` (includes `--no-default-features`).
Files you own: `crates/lw-sense/src/{power,tunnel,host,lib}.rs`, `crates/lw-check/src/host.rs`, `crates/lw-model/src/model.rs`, `crates/lw-core/src/analyze/attribution/**`, `crates/lw-core/src/analyze/attribution_tests.rs`, `crates/lw-core/src/analyze/stages/{masking,observer}.rs`, `crates/lw-core/src/analyze/markdown.rs`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/{locale_en,locale_uk}.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/{HOST-ISOLATION-SCENARIOS,INCIDENT-ATTRIBUTION}.md`, `CHANGELOG.md`, `tasks/0219-*.md`.

## Follow-ups

Part a (collect) is built in `t3/task-0219-r2`. Open: part b, the analyzer wave.

- (Part b is task 0600.) Boxes 3 to 6 above: suspect `PowerChange`, blind M7, Observer Trust reasons, every surface (evidence and trust `Msg` codes, advice, Markdown, support pack, locale files, `dist`).
- (Done: `host_alert_uk` in `crates/lw-support-report/src/i18n/catalog.rs:63-83` has the four texts.) Surfaces of the four new alert names: `host_alert_uk` in `crates/lw-support-report/src/i18n/catalog.rs` has no Ukrainian text for them (it returns None). The generic readers of `HostAlert` (canary health reason `host_alert`, the context note `c_host`, marks, bundle) now also see them.
- `docs/INCIDENT-ATTRIBUTION.md` section 10 M7: still "not implemented".
- Decision of part a: the alerts `vpn_up` / `vpn_down` follow `tunnel_up` (a tunnel is up); the default route is in the detail text and in `vpn_default_route`.
