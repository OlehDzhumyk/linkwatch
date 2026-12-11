---
id: 0476
title: Journal reader: reopen only at the tail, fixed repeat window, back off on every empty scan
status: done
priority: p1
size: s
depends: 0474
branch: t3/w80-0476
---

## Why

Review 0474 r2 (reviews/2026-12-10-0474-claude-opus-5-5-r2.md). Each item can hide a host fault and blame it on the network.

1. f1: a hot add reopens the journal at the tail after one poll, also when the reader is behind. Unread backlog is skipped (a `firmware_restart` at entry 8 000 of a 10 000-line burst gives no `driver_reset`).
2. f2: the repeat window slides (a dropped repeat also refreshes the time). A crash loop every 8 s gives one fact at t=0 and none after.
3. f4 and the 0474 worker question: a scan of 250 ms or more does not back off (about 4 scans per poll). Coordinator decision 2026-12-10 (reviewer option 2): count every `raw == 0` step as empty.

## Done when

- [x] Reopen after a hot add only after a poll that reached the tail (last step `raw < BATCH`, `Polled::behind`); the full-backlog test asserts the backlog fact is seen; fix the "a few ms" row of the 0474 task file. Tests: `a_path_added_while_the_reader_is_behind_opens_again_only_at_the_tail`, `a_path_added_during_a_full_backlog_opens_again_at_the_tail_after_the_pause` (journal_task_tests.rs), `a_reader_behind_a_burst_is_behind_until_a_poll_reached_the_tail` (lw-sense journal/tests.rs).
- [x] Fixed repeat window: store the time only when the event passes; test: a crash every 8 s for 60 s gives a fact each window (`a_crash_loop_gives_a_fact_each_repeat_window`).
- [x] Every `raw == 0` step counts toward `empty`; the class does not use the wall clock; worst-case latency stays under `DRIVER_RESET_MAX_OFFSET_S` (`a_scan_longer_than_its_step_wait_backs_off_too`; latency: reader.rs back-off comment).
- [x] Optional nits f3, f5, f6 of the same review, if each is one small change (f3: `a_line_that_names_a_monitored_interface_is_its_firmware_restart`; f5: template row `sky2`; f6: state table row, no code, as the review says).
- [x] CHANGELOG `Unreleased` / Fixed: one line.
- [x] Owned files: crates/lw-sense/src/journal/**, crates/lw-run/src/journal_task.rs, crates/lw-run/src/journal_task_tests.rs, tasks/done/0476-journal-reader-reopen-only-at-the-tail-fixed-repeat-window-b.md, tasks/done/0474-0423-round-3.md, CHANGELOG.md

## How to check

Full CI on the CI host; tests that fail on the 0474 head.

## State table (hot add, repeat window, back-off)

| Case | Result |
|---|---|
| Reader at the tail + hot add | the poll is not `behind`: after it (and its `BUSY` pause, if full) the reader closes and a new one opens with the new list; no `gap`, no pause |
| Reader behind + hot add | the reader polls on to the first poll that is not `behind`, then opens again: the backlog (a `firmware_restart` at entry 8 000 of 10 000) is read |
| A last step of exactly 512 entries | still `behind`: the next poll reads 0 entries and is at the tail |
| Two hot adds in one poll, or a second one while behind | one new open with all new names |
| Journal unreadable + hot add | the next try after `RETRY` (60 s) reads the new list: one try a pause |
| A host that writes more than the read budget for good | the reader stays `behind` and does not open again; the new path's units are not in the filter until it catches up (kernel lines are read for every path) |
| A crash that straddles a reopen (0474 r2 f6) | the new reader has a new repeat table: at most one extra fact and one extra `driver_reset` within 10 s, once per new interface name. No fix (review: bounded) |
| Two readers at once | never: `read` returns and drops the reader before the next `open`, in the same thread |
| A crash loop (every 8 s) | fixed window: a fact and an alert at 0, 16, 32, 48 s; a dropped repeat does not move the window |
| A scan of 300 ms that reads nothing (unreadable file, many archived files) | empty: after 2 such steps in a row (over polls) the poll sleeps the rest of its 1 s; one scan a poll |
| Idle journal | one waited step (at most 250 ms, inotify wakes at once on a write) and a sleep of about 0.75 s; a hit written in the sleep is read by the first step of the next poll: about 1 s, under `DRIVER_RESET_MAX_OFFSET_S` (5 s) |

## Decisions

- `Polled::behind` is the last step of the poll read `BATCH` (512) entries (review f1 option). It is conservative: a last step of exactly 512 entries at the tail costs one more poll before the reopen.
- No bound on the wait for the tail: a reopen while behind skips the backlog, which is the defect. A reader that never reaches the tail is already late for every hit.
- f3: a firmware line's first word (before `: `, without a space) is the `iface` of the hit; the facts store it only when it names a monitored interface (lookup only, as for other templates).
- f5: `adm8211`, `aqc111`, `b44`, `r8126`, `rtl8180`, `rtl8187`, `sky2` added to `DIGIT_DRIVERS` (27 names).
- f6: no code; the state table row records the bound (review: "Fix: none needed now").
- The slow-scan test uses a step wait of zero (every scan is longer than its wait) and counts steps, with no wall-clock assert. The old unit table of `empty_step` is gone with the function: the class is now `raw == 0`.
