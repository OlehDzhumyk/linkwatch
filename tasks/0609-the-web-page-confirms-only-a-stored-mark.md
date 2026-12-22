---
id: 0609
title: The web page confirms only a mark that is stored
status: todo
priority: p2
size: s
depends: 0607, 0569
branch:
---

## Why

Review 0607 r1, point 9 (`reviews/2026-12-22-0607-claude-opus-5-6-r1.md`), by reading:
- `mark_post` (`crates/lw-web/src/api/marks.rs:78`) answers 200 while the record is still in the queue, so the page shows "Marked at ..." for a mark that the store can lose. The 429 text "the mark {id} is it" has the same fault.
- A full queue is given as "linkwatch is not running" (`marks.rs:54`).
`linkwatch mark` has the correct behaviour since 0607.

## Done when

- [ ] `POST` of a mark answers 200 only after the store has written it. The wait is bounded and does not hold an async thread or the desk lock.
- [ ] Queue full, not written and no answer give 503, each with its own true text; "no answer" says that the mark can be there.
- [ ] A lost first mark does not cause a 429 for the next one.

## How to check

Rejects: the answer is 200 with a full disk or a full queue. One test row for each case in `mark_tests.rs`.
Model: Opus.
