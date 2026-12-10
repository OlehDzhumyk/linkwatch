---
id: 0489
title: "Release quality review must: pack incident table from counted sessions; DNS headline names router or provider"
status: done
priority: p1
size: m
depends: 0462
branch: t3/w99-0489
---

## Why

Release quality review (2026-12-10, range adb33e49..754d2350; accuracy 7/10). The support pack
incident table reads episodes of every session (`crates/lw-support-report/src/facts.rs:62`,
`add_episodes` :262), while the headline, layer counts and ask times read only
`pack_rules::counted_episodes` / `counted_sessions` (0412-0414). So an ISP sees network rows that
no clean point confirmed, against the pack's own headline. Kind: analyzer accuracy (pack). Model: Opus.
Golden snapshots may change: explain each entry (Golden-change line).

Decisions (coordinator, owner may revert):
- Must fix form: build the incident rows from the counted sessions only (one rule, matches the headline).
- Should 1: when the lease names no provider resolver (only the gateway) and the router times out, the headline says "the router or the provider DNS behind it", not "check the router". A lease server that is a public resolver is not called "the provider's DNS servers".

## Done when

- [x] Pack incident rows, `incidents_total` and `listed` (bundle spans) come from counted sessions only; JSON, Markdown, HTML and `short_text` agree.
- [x] Two rows in `tests/wifi_only.rs` (0412 state table): (a) A and B polluted, B has 3 network `line_problem` episodes, audience `isp` -> headline `all_points_polluted` and 0 rows; (b) A clean and up, B polluted as above -> 0 B rows. Both fail on master.
- [x] `attribution/network.rs:157` `dns_router`: router 4/4 failed by timeout, provider 0/0, public 3/3 -> headline names router or provider DNS; a public resolver given by the lease is not named "provider" (`dns_provider`). Test rows fail on master.
- [x] `evidence/report.rs:39`: on `NoIncident` the entry sets `network_caused` to `None` (index and `/api/sessions/{id}/evidence`); a 70 s live outage with a healthy canary that makes no episode -> `network_caused: null`. Fails on master.
- [x] Message codes and both locales for the new headline text.

## How to check

`ak check fast`; full CI; `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh` (local golden) when the local image works, else say so.
