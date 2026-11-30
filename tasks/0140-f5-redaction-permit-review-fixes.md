---
id: 0140
title: F5: redaction leaks, disk permit, no-link span after a clock step (quality review of 76cb64e..893adbd)
status: doing
priority: p0
size: m
depends: 
branch: t3/f5-redaction-permit-review-fixes
---

## Why

The Opus quality review found three secrets that the support pack still leaks, a permit that is
freed while a read goes on, and a refactor that changes a verdict after a clock step back.

## Done when

- [ ] `redact/paths.rs`: `password = x` and `"password" : "x"` are masked (key, then a token that is only `=` or `:`).
- [ ] `redact/paths.rs`: `scheme://user:pass@host` masks `user:pass`, in Standard and Strict.
- [ ] `redact/ip.rs`: Strict masks an IPv4 address followed by a full stop.
- [ ] `redact/paths.rs`: compound keys (`api_key`, `x-api-key`, `"auth": "v"`) mask a value after a space.
- [ ] `redact/ssid.rs`: `ssid=My Home WiFi` masks the whole SSID (stop at the next ` key=`).
- [ ] `web/api/mod.rs`: the disk permit moves into the `spawn_blocking` closure.
- [ ] `analyze/engine.rs`: a no-link span end never goes back (`iv.1 = iv.1.max(ts + tick)`); `context.rs` uses the same `overlapping()` lookup as `cross_path.rs`; a table case covers the clock step.
- [ ] `session/cap.rs`: the counting pass does not parse envelopes (byte scan, dedupe by `seq` only), or the counts are cached per day file and size.
- [ ] Each item has a test that fails without the fix.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).
