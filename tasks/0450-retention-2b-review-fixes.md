---
id: 0450
title: 0326 round 2b review r1 fixes: memory bound measured, queue test isolation, cut marks on every surface
status: done
priority: p1
size: m
depends: 0326
branch: t3/w45-0326-2b
---

## Why

Opus review r1 of 0326 round 2b (branch t3/w45-0326-2b, head 9fd937df): 1 must, 8 should, 1 nit.
ak allows no third review round on 0326, so the findings live here.
Review text: .git/handover/review-0326-2b-opus.md (main checkout).

## Done when

- [x] f1 (must): the 60-day memory test runs once; its VmHWM number goes into ROADMAP §9; the window constant follows the number.
- [x] f2: the run-loop tests do not share the global heavy queue (no flaky parallel test).
- [x] f3: test (d) uses enough data and the real caller, and fails when the rebuild runs on the tick task.
- [x] f4: the Markdown cut mark works with per-path times (two paths).
- [x] f5: the web UI marks cut rows and the Sessions list shows the kept start (or a follow-up task with the owner's yes).
- [x] f6: the support pack does not call a cut a monitor gap.
- [x] f7: the hourly pass does not delete age days that a queued job owns.
- [x] f8-f10: fixed or closed with a reason in the review record.

## How to check

- Full CI on the CI host is green (tests of f2-f7, f9, f10 run there).
- f1: `cargo test --release -p lw-session sixty_day -- --ignored --nocapture --test-threads=1` in local Docker; compare with ROADMAP §9.

## Record

- f1: the owner's coordinator ran the test at 9fd937df (local Docker, release): VmHWM 30580 kB (day 30), 33796 kB (day 60). Numbers in ROADMAP §9. The window stays 7 days: the peak is far below the 96 MB bound. The test day now has heartbeat and router lines (about 233 000 lines a day, a recorded day plus the collector streams); it asserts on absolute VmHWM and on the day-60/day-30 ratio. The larger day was not run.
- f5: the web UI cut mark is done. The Sessions list kept start is a follow-up: it needs `crates/lw-web/src/api/sessions.rs` and its types (not in the file list).
- f8: not fixed. The window build is one job of the serial heavy queue, so two window builds never run at once. A support pack or another session's load still goes through the web `build_permit` and can run next to a queue job. Joining the two needs a change of who owns the permit in lw-web; follow-up.
- f9: fixed: in window mode, with no `retention` event in the window, the saved retention state of the data folder gives the facts.
- f10: fixed: a day change that does not move the first day read keeps the analyzer; a failed build has its own text (`f_report_build_failed`).
