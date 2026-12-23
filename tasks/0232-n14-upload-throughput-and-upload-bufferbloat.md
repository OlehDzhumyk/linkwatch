---
id: 0232
title: N14: upload throughput test and bufferbloat under upload
status: dropped
priority: p3
size: m
depends: 0133
branch:
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "ISP and internet".
Spec (2026-12-22, draft for the owner): [docs/design/upload-test.md](../docs/design/upload-test.md).
It replaces the HTTP POST and the "bytes written" of this file, and splits the work into U1 to U8.
Its option C, a receiver on another computer at home, is now a separate spec: [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md)
(0708 to 0716). That one measures the home, this task measures the line.
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
`crates/lw-speed` tests download only; `f_bufferbloat` compares RTT during that test with idle RTT
(FS A9). Cable and DSL uplinks are small and often have the worst queues: a video call freezes when
someone uploads photos.

1. **Feasibility.** Possible with an upload endpoint (a server that accepts POST and discards the
   body; a config list, empty by default, or the user's own server). Limits: upload uses data on
   metered lines (off by default; never on a path marked metered); it saturates the uplink, so it
   provokes load incidents on this host and sibling observers (FS A9, B8 rules apply); a Pi CPU
   limits the rate (plain HTTP only, no TLS).
2. **How.**
   - New `crates/lw-speed/src/upload.rs`: HTTP/1.1 POST with `Content-Length`, the body written from
     one fixed buffer (no allocation per chunk), stop at `max_bytes` or timeout; rate from bytes
     written and the server's reply time; explicit timeouts.
   - Model: `SpeedResult.direction` (`down | up`); samples during the test keep `speedtest_active`
     (load rules unchanged).
   - Core: `f_bufferbloat` per direction: internet RTT during upload ≥ idle + `BLOAT_MIN_MS`
     (the existing download rule's limit, shared, named in `limits`). Upload speed in the speed
     table and the support pack.
   - Capability: none. Cost: the test itself (default every 6 hours, like download, when enabled).
3. **Scenarios.**
   1. Bloated cable uplink. Monitor: idle RTT 15 ms; 600 ms during upload. Result:
      `f_bufferbloat_up`; advice "turn on smart queue management (SQM) in the router". Surfaces:
      findings in web and Markdown, support pack (EN and UK), speed table.
   2. Both paths drop 4 s during our upload test. Result: a load incident (IA A15),
      `host_and_network`, counted as network weakness under load.
   3. Negative: the upload server does not answer. Result: error recorded, not an outage (FS C8).
   4. Negative: a metered path. Result: no upload test on it.
4. **Test plan.** Upload client test against a local test server (bytes, timeout, server error);
   finding table per direction. Fails on master: scenario 1 gives no finding.
5. **Peripheral** (the download test and load rules exist; upload adds a direction). Frozen until
   after release 0.14.0 (task 0133).

## Done when

- [ ] Upload test with byte and time limits; off by default; never on a metered path (test).
- [ ] `SpeedResult.direction`; old sessions read as `down`; golden files do not change.
- [ ] `f_bufferbloat_up` with the shared named limit; rows for scenarios 1-4 pass.
- [ ] Every surface: speed table, findings, Markdown, support pack EN and natural UK, advice, locales, ts-rs bindings, `dist`; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0232 scripts/ci.sh --docker`.
Files you own: `crates/lw-speed/src/{upload,lib}.rs`, `crates/lw-run/src/background.rs`, `crates/lw-config/src/**`, `crates/lw-model/src/model.rs`, `crates/lw-core/src/analyze/{detect,limits}.rs`, `crates/lw-core/src/analyze/stages/iface_report.rs`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/**`, `src/web/ui/dist/**`, `CHANGELOG.md`, `tasks/0232-*.md`.

## Dropped

Owner 2026-12-23: postponed, do not build it. The spec docs/design/upload-test.md stays. Open it again only on the owner's word.
