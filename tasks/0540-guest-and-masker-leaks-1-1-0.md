---
id: 0540
title: Guest view and masker leaks found by the neon B review of 1.1.0
status: doing
priority: p1
size: m
depends:
branch: t3/task-0540
---

## Why

Neon review B of v1.0.0..v1.1.0 (2026-12-19, gemini-4-neon; report `.git/handover/neon-1.1.0/out-B.md`): 9 MUST and 1 SHOULD, all marked CONFIRMED by the reviewer. The coordinator checked only that `GET /api/site` takes no role (f2). Every finding starts with a failing test. A finding that does not fail on master is rejected with its proof (coordinator rule), not fixed.
Invariant: a guest, a push, a support pack and an evidence bundle never hold an address, a MAC, an SSID or a raw MAC-form interface name (`wlx...`). The owner view does not change.

## Done when

Each item: a failing test first, then the fix, then the owner view unchanged.

- [ ] f1 `crates/lw-web/src/api/guest_view.rs:119,142,211`: `link.ipv4` and `link.gateway` reach a guest on `/api/status`, `/api/events`, `/api/sessions/{id}/events`, `/api/live`.
- [ ] f2 `crates/lw-web/src/api/site.rs:22`: `GET /api/site` ignores the role: `mac`, `bssids`, the building `address` and `notes` of `site.toml` reach a guest.
- [ ] f3 `crates/lw-web/src/api/marks.rs:94`: `GET /api/marks` skips the guest view (`wlx...` in `incident`, `msg.text`, `msg.args.place`).
- [ ] f4 `crates/lw-web/src/api/live.rs:182`: `GET /api/status` gives a guest the `first_run` check lines with the host and gateway IPv4.
- [ ] f5 `crates/lw-store/src/evidence/redact.rs:127,336`: `HostSample.wifi_power_save` keeps a raw `wlx...` key in a bundle and an `admin` pack.
- [ ] f6 `crates/lw-support-report/src/marks.rs:54`: `add_marks` skips `alias_mac_names` on `line` and `Redactor::text` on `note`.
- [ ] f7 `crates/lw-model/src/redact_ip.rs:105`: `parsed_at` leaks an IPv6 address followed by `.` or `:` and a hex-like word or a port (`fd00::1.dev`, `fe80::1:deadbeef`).
- [ ] f8 `crates/lw-model/src/redact.rs:66`: a kept IPv6 address skips its `%<zone>`: `wlx...` leaks in `Push` and `PackStrict`.
- [ ] f9 `crates/lw-model/src/redact_ssid.rs:40,56,66`: an SSID in escaped quotes, or unquoted and starting with `(`, is not masked.
- [ ] f10 `crates/lw-web/src/api/guest_view.rs:109,139`: `PathTrace.target` and `SpeedResult.url` are not cleaned for a guest.
- [ ] A table test: every JSON route a guest can call is run with a guest role over one fixture that holds an address, a MAC, an SSID and a `wlx...` name; none appears in the body (a new route fails the test until it is listed).

## Notes

Model: Opus (privacy risk path). Reviewer: Opus, and a second-family pass (neon) on the joint diff. Real exposure today: only where a guest link, a shared pack or a bundle leaves the owner (the lab host has no `site.toml`). Release 1.1.1 only on the owner's word.

## How to check

Full CI on the CI host; `ak privacy` on the diff.
