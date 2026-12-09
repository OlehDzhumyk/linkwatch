---
id: 0450
title: 0326 round 2b review r1 fixes: memory bound measured, queue test isolation, cut marks on every surface
status: todo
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

- [ ] f1 (must): the 60-day memory test runs once; its VmHWM number goes into ROADMAP §9; the window constant follows the number.
- [ ] f2: the run-loop tests do not share the global heavy queue (no flaky parallel test).
- [ ] f3: test (d) uses enough data and the real caller, and fails when the rebuild runs on the tick task.
- [ ] f4: the Markdown cut mark works with per-path times (two paths).
- [ ] f5: the web UI marks cut rows and the Sessions list shows the kept start (or a follow-up task with the owner's yes).
- [ ] f6: the support pack does not call a cut a monitor gap.
- [ ] f7: the hourly pass does not delete age days that a queued job owns.
- [ ] f8-f10: fixed or closed with a reason in the review record.

## How to check

Opus re-review on task 0450 (round 2); local golden check; full CI on the CI host.
