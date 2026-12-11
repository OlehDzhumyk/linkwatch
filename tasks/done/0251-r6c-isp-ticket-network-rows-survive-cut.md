---
id: 0251
title: R6c: the ISP ticket keeps network-caused rows ahead of the 50-row cut (review 6, must fix)
status: done
priority: p1
size: xs
depends:
branch: t3/linkwatch-task-0251
---

## Why

Opus review 6, architecture must fix; checked by the coordinator.

`incident_rows::build` (`incident_rows.rs:119`) keeps the `MAX_ROWS` (50) longest episodes of every kind;
later `render.rs:85-89` orders the ISP ticket "network-caused first" on what is left. Failing input:
50 inconclusive episodes of 120 s and 2 network-caused episodes of 7 s. Wrong output: the ticket lists
5 inconclusive rows and says "5 of 52 incidents shown: network-caused first". Fix: the network-first
choice happens before the cut (network rows are kept ahead of `MAX_ROWS`). Add a row with more than
50 inconclusive episodes (`pack_text.rs` has 7). Subtraction: one `incidents_shown` with an order
argument instead of `incidents_shown_network_first` (`i18n.rs`, `render.rs:87-95`).

Model: Sonnet. Kind: behaviour change (support pack text).

## Done when

- [x] The row with 50 inconclusive and 2 network-caused episodes fails on master and passes after the fix. Full CI passes; no golden change unless explained.

## How to check

`TARGET_VOLUME=lw-target-0251 scripts/ci.sh --docker`.
Files you own: `crates/lw-support-report/src/**` (not `redact/`), `CHANGELOG.md`, `tasks/done/0251-*.md`.

