---
id: 0464
title: Redact an IPv4 address or a MAC that follows a colon (0459 review f1)
status: done
priority: p1
size: s
depends: 0459
branch: t3/w65-0464
---

## Why

Review `reviews/2026-12-09-0459-claude-opus-5-5-r1.md` f1: the 0459 start check in `crates/lw-notify/src/redact.rs:30` treats a `:` before a token like a letter. An IPv4 address or a MAC right after a colon is no longer redacted in a push (`upstream:192.168.1.1`, `bssid:02:00:00:00:00:09`). The base redacted both, so this is a privacy regression. No detector writes such text today, but advisor bodies are free text. Kind: collector (push privacy). Model: Sonnet.

## Done when

- [x] Only the IPv6 scan may start at `:`; the MAC and IPv4 scans keep the base start check.
- [x] An IPv6 address after a label colon (`gateway:fe80::1`, `dns:fd12:3456::7`) is redacted; the tail of a public address is not cut (coordinator decision, same branch).
- [x] Test rows in the push redaction table: `upstream:192.168.1.1` and `bssid:02:00:00:00:00:09` become role words; `12:30:45`, `1.2.3.4` and `dead:beef` stay; each new row is red on the 0459 code.
- [x] No new Verdict, cause or Attribution; golden diff empty.

## How to check

Full CI on the CI host; show the new rows red with the fix reverted.

## Follow-ups

- `port 2000:fe80::1` is not redacted: the run parses as one global address (2000::/3), so the tail is not cut. The same trade-off as the public-tail rule (review r1 f3). Fix only with a structured field.
- `gw 10.0.0.1:fe80::1` keeps the IPv6 address: the IPv4 scan takes the last octet, so the run from `1:` never starts (review r2 f1, pre-existing on aee58dc8). No detector text has this shape now. Fix only with a structured field.
