---
id: 0299
title: "One-path layer verdict: leftovers of the second-family review"
status: done
priority: p2
size: s
depends: 0300
branch: t3/implement-brief-0300-on-base
---

## Why

Second-family review (2026-12-06) of 0283, items kept out of round 1. Model: Opus.

## Done when

- [x] `classify.rs` `is_no_link` window: `[(Wifi, WanDown), (Ethernet, LinkDown)]` within `WIRED_LINK_LOSS_WINDOW_S` of the cable loss (a router crash) must not blame the internet or line. A table row fails on Base.
- [x] `verdict/mod.rs` `tally()`: `SinglePath` (9) outranks `LineProblem`, `InternetProblem`, `Dns` and `UpstreamProblem` in a tie; the comment says "vaguest first". Decide the order, one row.
- [x] `src/web/ui/src/now.ts` `liveSentence()` gives the one-path caveat when `liveReport` does not agree yet; same for `ask.rs:41` (`isp_check_access_line` text).
- [x] Each golden diff entry explained; CHANGELOG.
- [x] Owned files: crates/lw-core/src/classify.rs, crates/lw-core/src/classify/**, crates/lw-core/src/verdict/**, crates/lw-support-report/src/**, src/web/ui/src/**, src/web/ui/dist/**, testdata/golden/**, CHANGELOG.md, tasks/done/0299-*.md

## How to check

`TARGET_VOLUME=lw-target-0299 sh scripts/verify-changed.sh`, then full CI.
