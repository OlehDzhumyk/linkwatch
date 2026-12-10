---
id: 0476
title: Journal reader: reopen only at the tail, fixed repeat window, back off on every empty scan
status: todo
priority: p1
size: s
depends: 0474
branch:
---

## Why

Review 0474 r2 (reviews/2026-12-10-0474-claude-opus-5-5-r2.md). Each item can hide a host fault and blame it on the network.

1. f1: a hot add reopens the journal at the tail after one poll, also when the reader is behind. Unread backlog is skipped (a `firmware_restart` at entry 8 000 of a 10 000-line burst gives no `driver_reset`).
2. f2: the repeat window slides (a dropped repeat also refreshes the time). A crash loop every 8 s gives one fact at t=0 and none after.
3. f4 and the 0474 worker question: a scan of 250 ms or more does not back off (about 4 scans per poll). Coordinator decision 2026-12-10 (reviewer option 2): count every `raw == 0` step as empty.

## Done when

- [ ] Reopen after a hot add only after a poll that reached the tail (last step `raw < BATCH`); the full-backlog test asserts the backlog fact is seen; fix the "a few ms" row of the 0474 task file.
- [ ] Fixed repeat window: store the time only when the event passes; test: a crash every 8 s for 60 s gives a fact each window.
- [ ] Every `raw == 0` step counts toward `empty`; the class does not use the wall clock; worst-case latency stays under `DRIVER_RESET_MAX_OFFSET_S`.
- [ ] Optional nits f3, f5, f6 of the same review, if each is one small change.
- [ ] CHANGELOG `Unreleased` / Fixed: one line.
- [ ] Owned files: crates/lw-sense/src/journal/**, crates/lw-run/src/journal_task.rs, crates/lw-run/src/journal_task_tests.rs, tasks/0476-journal-reader-reopen-only-at-the-tail-fixed-repeat-window-b.md, tasks/0474-0423-round-3.md, CHANGELOG.md

## How to check

Full CI on the CI host; tests that fail on the 0474 head.
