---
id: 0233
title: N15: router telemetry adapters (SNMP, vendor REST, read-only SSH): reboot reason, CPU, memory, conntrack, logs, AP-side client view
status: blocked
priority: p3
size: l
depends: 0133
branch: t3/task-0233
---

## Why

Blocked (2026-12-22): the owner has no OpenWrt router, so nothing is built now (D1, option a). The
decisions D2 to D5 wait until a router for the test is there.

Spec (2026-12-22, draft for the owner): [docs/design/router-telemetry.md](../docs/design/router-telemetry.md).
It splits this task into steps B2 to B9. It corrects scenarios 2 and 3 and drops the fields that no
checked source gives (sections 3.2, 4.3, 4.6). Where the text below differs, the spec is newer.

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "router"; ROADMAP §3.
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
What exists: the UPnP poller (uptime, WAN status, link rates, bytes; causes `router_reboot`,
`router_wan_down`), the on-demand audit (SNMP IF-MIB errors, OpenWrt board, MikroTik uptime,
TR-064, ports; `crates/lw-router/src/audit.rs`), and the pasted router log (`parse_router_log`).
Not covered: router CPU or overheating, a full NAT table (IA §9 rows 15 and 16), reboot reasons,
and what the access point sees of the monitor.

1. **Feasibility.** Possible with router access (a password or an SNMP community), read only.
   Limits: every vendor differs; provider-locked routers often offer only TR-064 or nothing; SSH
   exists only on OpenWrt, MikroTik and some others; screen-scraping web pages is excluded
   (ROADMAP §3). Rules of the audit stay: `validate_local_host`, timeouts ≤ 3 s, bounded replies,
   credentials only in RAM, nothing secret in logs or sessions.
2. **How.**
   - Periodic `RouterSample` fields (optional): `cpu_pct`, `mem_used_pct`, `temp_c`,
     `conntrack_count`, `conntrack_max`, `reboot_reason`, `wan_session` (PPPoE up or down),
     `log_lines` (filtered, only lines since the last poll, at most 50).
   - Adapters behind the `router-audit` feature, one file each in `crates/lw-router/src/telemetry/`:
     SNMP v2c (HOST-RESOURCES-MIB `hrProcessorLoad`, `hrStorage`; UCD-SNMP load and memory;
     `sysUpTime`) with `snmp2`; OpenWrt ubus JSON-RPC (`system info`; `file read` of
     `/proc/sys/net/netfilter/nf_conntrack_count` when the rpcd ACL allows; `log read`); MikroTik
     REST (`/rest/system/resource`, `/rest/log`, the wireless registration table); read-only SSH
     only after an ADR approves a pure-Rust SSH crate (allowlisted commands only: `cat` of fixed
     procfs files, `logread -l 50`, the AP station dump).
   - AP-side client view: from the same adapters, only for the monitor's own MAC (other clients are
     counted, never stored, as in `lan.rs`): signal as the AP hears it (uplink), rates, inactive
     time, the AP's disconnect log lines, channel utilization.
   - Core rules (`attribution/network.rs`), independent (router side): `router_overload` (CPU ≥
     `ROUTER_CPU_PCT` or memory ≥ `ROUTER_MEM_PCT` in `[start − 60 s, end]`), `router_nat_full`
     (conntrack ≥ 95 % of max), reboot reason as text for `router_reboot`, an AP log line about the
     monitor's MAC within ±15 s = `ap_disconnect` even when nl80211 missed it. Finding
     `f_uplink_weak`: the AP hears the monitor at ≤ −75 dBm while the monitor hears the AP at
     −60 dBm or better.
   - Capability: none on the host. Cost: one poll per `[router] interval_s` (≥ 10 s), replies
     ≤ 64 KiB, parsed off the probe loop; on the router only read requests.
3. **Scenarios.**
   1. Router CPU overload (IA §9 row 15). Setup: the router CPU sits at 100 % in the evening.
      Monitor: gateway RTT spikes; both paths lose 5 s; `cpu_pct` 100. Result: `router_problem`,
      `network`, high, cause `router_overload`. Surfaces: headline cause, Markdown, support pack
      router section (EN and UK), advice, alert.
   2. NAT table full (IA §9 row 16). Setup: a torrent client on another PC. Monitor: new TCP
      connects fail, ICMP fine, conntrack 65 500 of 65 536. Result: cause `router_nat_full`; advice.
   3. AP-side deauth. Monitor: nl80211 missed it (driver); the AP log shows the monitor MAC
      disconnected for inactivity at the outage start. Result: `network`, high (`ap_disconnect`).
   4. Negative: wrong credentials. Result: the audit says "no access"; no telemetry; verdicts as
      today; no secret in logs, sessions or the support pack (test).
   5. Negative: router CPU high only during our own speed test. Result: the load-incident rule
      applies first; `router_overload` is only a note.
4. **Test plan.** Parser tests per adapter from synthetic JSON, SNMP varbinds and log text (generic
   names only; no real router models in fixtures); cause rows for scenarios 1-3, 5; a redaction
   test for scenario 4. Fails on master: scenarios 1-3 have no router cause.
5. **Peripheral** (ROADMAP freezes SNMP and MikroTik adapters). Frozen until after release 0.14.0
   (task 0133). Split into commits per adapter. 0234 depends on it.

## Done when

- [ ] First step (B1 of the spec, from 0239): the types for router and modem readings in `lw-model`. UPnP fills them, the report is unchanged, and a fake source with a reboot event reaches the reboot rule of today. The analysis reads only these types.
- [ ] Telemetry adapters for SNMP, OpenWrt and MikroTik behind `router-audit`; `--no-default-features` builds without them.
- [ ] An ADR decides on SSH (crate, allowlist) before any SSH code.
- [ ] Causes `router_overload`, `router_nat_full`, AP-log `ap_disconnect`, finding `f_uplink_weak` with named limits; rows for scenarios 1-5 pass.
- [ ] Every surface: headline cause, Markdown, support pack EN and natural UK, advice, alerts, router panel, locales, ts-rs bindings, `dist`; ROADMAP §3 and IA §9 rows 15-16 updated; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0233 scripts/ci.sh --docker`.
Files you own: `crates/lw-router/src/**`, `crates/lw-router/Cargo.toml`, `crates/lw-config/src/**`, `crates/lw-model/src/model.rs`, `crates/lw-run/src/background.rs`, `crates/lw-core/src/analyze/attribution/**`, `crates/lw-core/src/analyze/attribution_tests.rs`, `crates/lw-core/src/analyze/detect.rs`, `crates/lw-core/src/verdict/**`, `crates/lw-support-report/src/**`, `src/web/ui/src/**`, `src/web/ui/dist/**`, `docs/adr/**`, `docs/{ROADMAP,INCIDENT-ATTRIBUTION}.md`, `CHANGELOG.md`, `tasks/0233-*.md`.
