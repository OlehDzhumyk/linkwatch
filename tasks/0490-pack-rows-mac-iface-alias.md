---
id: 0490
title: "Pack rows give a MAC-form interface name its alias (0486 rest)"
status: todo
priority: p1
size: s
depends: 0486, 0489
branch:
---

## Why

Task 0486 gave a MAC-form interface name (`wlx<12 hex>`, `enx<12 hex>`) an alias in bundle
lines and push titles. The support pack rows copy `iface` in files that task 0489 owned at that
time, so this part waits for both merges. ADR 0018: a MAC becomes a role. Kind: privacy. Model: Sonnet.

## Done when

- [ ] Pack rows (`crates/lw-support-report/src/incident_rows.rs`, `points.rs`, `evidence.rs`, `render.rs`) show the alias of 0486 for a MAC-form name in every audience output (JSON, Markdown, HTML, short_text); `wlan0` stays; one rule (the 0486 function), no copy.
- [ ] Test row: a pack with `wlx00c0ca123456` has no 12-hex MAC in any output; fails on master.

## How to check

`ak check fast`; full CI.
