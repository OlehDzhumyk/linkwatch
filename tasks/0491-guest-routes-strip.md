---
id: 0491
title: "Guest readers get no SSID, BSSID, gateway or hop on any route (0486 rest)"
status: done
priority: p1
size: m
depends: 0486
branch: t3/w101-0491
---

## Why

Task 0486 stripped SSID, BSSID, router model, DNS server and ISP hop for a guest in
`/api/live`, `/api/status`, `/api/scan` and events. Review 0486 r2 found the same values on
other routes; all were on master before 0486. A guest exists only with a token and a guest link
or `view = "open"`, so the default install is not hit. Kind: privacy. Model: Opus.

## Done when

- [x] A guest gets no SSID, BSSID, gateway IP or MAC, ISP hop, DNS server address or router model from `/api/report`, `/api/sessions/{id}/summary`, `/api/support-report`, `/api/compare` and the evidence routes; the owner output is unchanged.
- [x] A guest gets no `session.note` in `/api/status` and no `note` in `/api/sessions` (free text the owner wrote; may hold place or names).
- [x] A guest gets no `gateway_ip`, `gateway_mac` or audit detail from `GET /api/router/audit` (feature `router-audit`, on by default; access.rs makes only pair and credentials owner-only).
- [x] Decide `HostAlert.detail` and `TaskRestart.error` (free text from the kernel and errors) for a guest: strip, or a LIMITS row with the reason.
- [x] One guest copy rule per record type (`guest_view.rs`), no `_` arm; a new field fails to compile or fails a test until it is decided.
- [x] Test row per route: guest response has none of the values; fails on master.
- [x] uevent lines store the alias of 0486, not the prefix (`enx`), or a LIMITS row says why not (stored data change: say it in the report).

## Brief note

Before code: a table of every route x every record type x every field, with keep/strip for a guest (0486 took 4 review rounds because each round found one more kind). The reviewer checks the table.

## Decisions (coordinator, owner may revert)

r1 f2 control.rs in this branch; f3 field-level alias; f4, f5 -> task 0492.

## Follow-ups (from 0486 r2, nits)

- `crates/lw-session/src/evidence/report_part.rs:37` compares index paths by equal strings (misses only a crash entry that holds the alias).

## How to check

`ak check fast`; full CI.
