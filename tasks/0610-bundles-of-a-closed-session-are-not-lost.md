---
id: 0610
title: Evidence bundles of a session that a split closed are not lost
status: doing
priority: p2
size: m
depends: 0607
branch: t3/task-0610
---

## Why

Review 0607 r2 (`reviews/2026-12-22-0607-claude-opus-5-6-r2.md`), by reading. After a split or a switch the bundles of the old session are built in the background. If the process stops at its limit, crashes, or the job fails, no later start builds them: a start continues only the newest session. Their entries stay `pending`. A split often occurs at the moment that a person marks.

## Done when

- [ ] R2-S2: the start builds the `pending` entries of closed sessions that are recent enough, or sets them to `failed` with a reason. No entry stays `pending` for ever. The start of the measurement does not wait for it.
- [ ] R2-S3: builds of different sessions run one at a time in the process (`crates/lw-store/src/evidence/jobs.rs:54`).
- [ ] R2-N1: retention keeps the days that a running or waiting job needs, also for a closed session (`crates/lw-store/src/retention/protect.rs`).
- [ ] R2-N2: if the open after a split fails, the process waits for the bundles as at a stop and gives the number that is left (`crates/lw-run/src/lib.rs`, `session_loop`).
- [ ] R2-N3: a trigger without an entry has its own warning text. R2-N4: `remove_temp_files` cleans `evidence/` too; `docs/STORE.md` §3 names the bundle wait and the 2 s limit.
- [ ] `docs/LIMITS.md` and `docs/design/canary-mark-and-stats.md` §1.4 say what is true after the change.

## How to check

Rejects: mark, split, kill before the build, start: the entry of the old session is still `pending`. State table: split, switch, stop, crash at each step, two splits in one minute.
Model: Opus.
