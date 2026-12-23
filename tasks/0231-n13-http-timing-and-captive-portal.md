---
id: 0231
title: N13: HTTP timing (connect, first byte) and captive-portal detection; TLS handshake time behind a feature
status: dropped
priority: p3
size: m
depends: 0674, 0675
branch:
---

## Why

**The plan is now [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md)** (sections 2.5, 4 and 9). It decides what linkwatch collects.
This file is the parent of the steps. Where the old plan below differs, the specification is right. The differences:

- There is no public default server: none was found whose terms allow this use. The HTTP probe is off by default.
- The interval is 300 s, not 60 s. The probe waits for speed tests and scans.
- The signs of NetworkManager and the stages of our own speed test come first. They open no new connection.
- TLS time is "later" (decision D3), so this task builds no feature `tls-probe`.
- Findings, headline, advice and alerts are not part of this task. A later task reads the data.

### Old plan (before the specification)

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "services".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
ICMP, TCP connect and DNS can all pass while web pages do not load: a captive portal (unpaid bill,
walled garden), a transparent HTTP proxy, or a slow TLS path. linkwatch has an HTTP client only for
the download test (`crates/lw-speed`).

1. **Feasibility.** Possible, no router access. Limits: a captive-portal check needs a third-party
   URL (a config list; the documented default is a public connectivity-check endpoint); servers and
   CDNs vary, so one slow URL proves nothing; TLS timing needs the TLS stack, which is not in the
   core build (ARCHITECTURE §3.5): it goes behind a new feature `tls-probe` that turns on `lw-tls`.
2. **How.**
   - New `crates/lw-speed/src/http_probe.rs` (the crate's `lib.rs` is in the size baseline: add only
     the module line): per probe, TCP connect time, request to first byte (TTFB), total for at most
     16 KiB; every 60 s per path (light profile: 300 s); explicit timeouts.
   - Captive portal: GET the connectivity URL; expect 204 or the known body. A 30x redirect or a 200
     with another body = captive or a rewriting proxy.
   - TLS (feature `tls-probe`): handshake time to the same hosts over `lw-tls`.
   - Core: finding `f_captive_portal` (internet unusable while ICMP passes; it becomes a path state
     detail, decided in the task); finding `f_http_slow` only when at least 2 different URLs have a
     TTFB above `HTTP_SLOW_MS` while ICMP RTT is normal (element `isp`: a proxy).
   - Capability: none. Cost: one small HTTP exchange per minute per path; paused during own speed
     tests.
3. **Scenarios.**
   1. Walled garden after an unpaid bill. Monitor: ICMP and DNS fine; HTTP gets 302 to a portal.
      Result: `f_captive_portal`; headline detail "the provider redirects web traffic (captive
      portal)". Surfaces: headline, Markdown, support pack (EN and UK), web, alert.
   2. Transparent proxy at the provider. Monitor: TTFB 2 s on both URLs; ICMP 20 ms. Result:
      `f_http_slow`, element `isp`.
   3. Negative: one URL's server is slow, the other is fine. Result: nothing (like FS C1).
   4. Negative: own speed test runs. Result: HTTP probe paused; nothing counted.
4. **Test plan.** HTTP response classifier table (204, 200 known body, 302, 200 other body,
   timeout); finding rules on synthetic records; build with and without `tls-probe`. Fails on
   master: scenario 1 is not seen.
5. **Peripheral** (adds a service layer; not needed for the core verdict). Frozen until after
   release 0.14.0 (task 0133).

## Done when

- [ ] Decisions D1 and D3 of section 9 are answered by the owner.
- [ ] Task 0674 is done: web signs without a new contact (section 4.2).
- [ ] Task 0675 is done, or dropped by decision D1 (section 4.3).
- [ ] TLS time (section 4.4) has its own task when D3 is "now". Else this box is checked with the text "later".
- [ ] One real session of 24 h on the lab host has `web_state` or its `reader_state`. The report gives counts only, no raw lines.
- [ ] A follow-up task names the first reader (findings for scenarios 1 to 4 of the old plan).

## How to check

The boxes above. The code checks are in the two step tasks.
Files you own: `tasks/0231-*.md`, the follow-up task file.

## Dropped

The steps are 0674 and 0675; the 24 h proof is 0755; TLS time is later (owner 2026-12-23).
