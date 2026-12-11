---
id: 0446
title: target network follow-ups: readiness rule, multi-session pack line, vpn_route test, check with start flags, fills to meta
status: done
priority: p2
size: s
depends: 0442
branch: t3/w37-0446
---

## Why

Follow-ups of 0442 round 3 (worker report and Opus review, .git/handover/review-0442-r3-opus.md, 2026-12-08).

## Done when

- [x] `lw-config` RULES get a `target_network` rule: readiness never says "GO" below a target WARN.
- [x] A support pack that compares two or more sessions shows the network end line.
- [x] `vpn_route` has its own test (review f4).
- [x] `check` takes the start flags (`--point`, `--label`, `--new-session`) into the next-start prediction, or says that it assumes a default start.
- [x] A broken site file does not print the `load_site` error line in `check` output twice.
- [x] A fill during a run is written back to `meta.json` (r2 note; after 1.0 if not cheap).
- [x] Owned files: crates/lw-check/**, crates/lw-config/**, crates/lw-run/**, crates/lw-support-report/**

## How to check

Full CI on the CI host; a red row per item first.
