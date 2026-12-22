---
id: 0234
title: N16: access-line statistics from the modem (DOCSIS, DSL, GPON, LTE) as line causes
status: blocked
priority: p3
size: l
depends: 0233, 0133, 0239
branch:
---

## Why

Blocked (2026-12-22): the owner has no OpenWrt router, so nothing is built now (D1, option a). The
decisions D2 to D5 wait until a router for the test is there.

Spec (2026-12-22, draft for the owner): [docs/design/router-telemetry.md](../docs/design/router-telemetry.md).
It fixes only the frame for `LineSample` (section 3.3). The fields need their own spec step (L1).

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "access line".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
Today a line fault is inferred from probes (gateway fine, beyond fails: `line_problem`, or
`upstream_problem` per ADR 0009) and from a pasted DOCSIS log (FS A4 "handled (log match)"). The
modem knows the physical truth: levels, noise margins, error counters, resyncs. A ticket with these
numbers is much stronger.

1. **Feasibility.** Possible with access to the modem (often the router itself); partly, because
   many providers lock the modem. Only structured interfaces (ROADMAP §3: no screen-scraping):
   - DOCSIS: SNMP DOCS-IF-MIB on the modem (`docsIfDownChannelPower`, `docsIfSigQSignalNoise`,
     `docsIfSigQCorrecteds`, `docsIfSigQUncorrectables`, `docsIfCmStatusT3Timeouts`,
     `docsIfCmStatusT4Timeouts`); many providers block it from the LAN.
   - DSL: TR-064 `WANDSLInterfaceConfig` `GetInfo` (SNR margin, attenuation, sync rates) and the
     DSL error counters (CRC, FEC, resync time); or SNMP ADSL-LINE-MIB / VDSL2-LINE-MIB.
   - GPON: optical receive and transmit power from the ONT where it has SNMP or a JSON API.
   - LTE or 5G router: MikroTik REST `/interface/lte/monitor` (RSRP, RSRQ, SINR), OpenWrt
     ModemManager over ubus; structured XML APIs of LTE routers.
   - Limits: counters reset on modem reboot (use deltas with reset handling); vendor meaning of
     "SNR" varies; polling a weak modem too often can hurt it (≥ 30 s).
2. **How.** Adapters in `crates/lw-router/src/line/` on 0233's telemetry framework, behind
   `router-audit`. New record `LineSample { kind: docsis|dsl|gpon|lte, ... }` in the `router`
   stream. Core rules (`attribution/network.rs`): independent cause `line_errors` (uncorrectable
   codewords or CRC delta > 0, or T3/T4 timeouts, in `[start − 120 s, end + 60 s]`); independent
   `line_resync` (DSL link uptime reset or DOCSIS re-ranging); `weak_mobile_signal` (RSRP ≤
   `LTE_RSRP_WEAK_DBM` or SINR ≤ `LTE_SINR_WEAK_DB`; not independent, like `weak_signal`; for the
   LTE path of task 0127). Session findings with sourced limits: DSL SNR margin below 6 dB, DOCSIS
   downstream power outside −15..+15 dBmV, GPON receive power below the class B+ sensitivity
   (ITU-T G.984.2). Capability: none on the host. Cost: one poll per 30-60 s.
3. **Scenarios.**
   1. DOCSIS noise ingress (FS A4). Monitor: both paths lose the internet 40 s; T3 timeouts +3;
      uncorrectables +12 000. Result: `line_problem`, `network`, high, cause `line_errors`.
      Surfaces: headline cause, support pack ISP ask with the numbers (EN and UK), Markdown, alert.
   2. DSL resync at 03:12. Monitor: DSL uptime reset; SNR margin 2.1 dB. Result: cause
      `line_resync`; finding "SNR margin too low"; ISP ask.
   3. LTE weak signal. Monitor: RSRP −117 dBm in the evening; loss on the LTE path only. Result:
      `network`, medium, cause `weak_mobile_signal`; advice "move the LTE router near a window".
   4. Negative: the modem shows no errors during a line outage. Result: no line cause; the probe
      verdict stands; a note "modem counters were clean" only. The blame does not move into the
      home.
   5. Negative: the modem does not answer. Result: nothing changes.
4. **Test plan.** Parser tests per source (synthetic SNMP varbinds, TR-064 XML, JSON; generic
   names, no real models); delta and reset tests; cause rows for scenarios 1-5. Fails on master:
   scenarios 1-3 have no line cause.
5. **Peripheral** (needs modem access; frozen like the other router adapters). Frozen until after
   release 0.14.0 (task 0133). Order: after 0233.

## Done when

- [ ] Line adapters for DOCSIS, DSL, GPON and LTE sources behind `router-audit`, with reset-safe deltas.
- [ ] Causes `line_errors`, `line_resync`, `weak_mobile_signal` and the session findings with sourced, named limits; rows for scenarios 1-5 pass.
- [ ] Every surface: headline cause, Markdown, support pack ISP ask EN and natural UK, advice, alerts, router panel, locales, ts-rs bindings, `dist`; FS A4 and IA §5a updated; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0234 scripts/ci.sh --docker`.
Files you own: `crates/lw-router/src/line/**`, `crates/lw-router/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-config/src/**`, `crates/lw-core/src/analyze/attribution/**`, `crates/lw-core/src/analyze/attribution_tests.rs`, `crates/lw-core/src/analyze/detect.rs`, `crates/lw-core/src/verdict/**`, `crates/lw-support-report/src/**`, `src/web/ui/src/**`, `src/web/ui/dist/**`, `docs/{FAILURE-SCENARIOS,INCIDENT-ATTRIBUTION}.md`, `CHANGELOG.md`, `tasks/0234-*.md`.
