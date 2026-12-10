---
id: 0492
title: "One text masker for addresses, MACs and SSIDs (pack, push, guest view)"
status: todo
priority: p2
size: m
depends: 0491
branch:
---

## Why

Review 0491 r1 f4: three maskers of free text exist: lw-support-report `redact` (ip.rs, mac.rs,
ssid.rs), lw-notify `redact.rs`, and lw-web `guest_view::scrub_text`. They differ (escaped
quotes, a MAC after `:`, SSID forms `ssid=Home`, `"ssid":"Home"`, `SSID: Home`). AGENTS.md: a rule
lives in one place. Kind: privacy, refactor. Model: Opus.

## Done when

- [ ] One text masker in lw-model (beside `alias_mac_names`): IPv4/IPv6 by scope, MACs (also after `:` or a hex letter, 0491 r1 f5), SSIDs in every form the three had, escaped quotes counted (0491 r1 f1).
- [ ] lw-support-report, lw-notify and lw-web call it; the old three are gone.
- [ ] One table test with the union of the three old test tables; owner and golden output unchanged.

## How to check

`ak check fast`; full CI.
