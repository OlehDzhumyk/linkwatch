---
id: 0211
title: S3: the provider ticket text shows network-caused rows before unattributed ones (review 5)
status: done
priority: p3
size: xs
depends: 0196
branch: t3/tasks-0211-0170-support-pack
---

## Why

Opus review 5, quality 7. The ticket text shows the 5 longest rows (`support_report/render.rs`).
Inconclusive episodes are often long, so all 5 can be "not attributed" and the first text a
provider reads has no confirmed time. For the `isp` audience pick network-caused rows first.

Model: Sonnet. Kind: behaviour change.

## Done when

- [x] A test with 5 long inconclusive and 2 short network rows shows the network rows; fails on the old code.

## How to check

`TARGET_VOLUME=lw-target-0211 scripts/ci.sh --docker`.
Files you own: `crates/lw-support-report/src/**`, `CHANGELOG.md`, `tasks/done/0211-*.md`.
