---
id: 0591
title: Platform seam: CI compiles the whole workspace for macOS and Windows
status: doing
priority: p2
size: xs
depends: 0585, 0590
branch: t3/task-0591
---

## Why

After 0590 every crate compiles for both targets. CI must keep it so. Design: section 6 of `docs/design/platform-seam.md`. This task closes 0404. Kind: refactor, no golden change.

## State (task 0611, 2026-12-22)

Done in 0602 and 0611: the first box. The third box is green in the device CI; the first GitHub run of the job `portable` is a box of 0611. The script checks the whole workspace with test code, two times: with named features and with `--no-default-features`. It takes about 30 s per target on the fast CI host, so it needs no cache.
The two targets in `deny.toml` and the text in ARCHITECTURE section 3.4 came with the branch of this task.
GitHub run 51071583892 (master): `portable` is green, 1 min 27 s for macOS and 1 min 10 s for Windows, the whole job. The limit of 5 minutes holds, so there is no cache.
Not covered: `lw-tls` and the features `cve` and `alerts`. That is task 0612.

## Done when

- [x] `scripts/check-portable.sh` checks the whole workspace, not a list, also with `--no-default-features`.
- [x] `deny.toml` has the two new targets, and `cargo deny check` passes. A new licence or advisory is a question for the owner.
- [x] CI is green for both targets; the time per target is in the report. If it is over 5 minutes, the patch adds a cache or a longer limit.
- [x] ARCHITECTURE section 3.4 says what the check covers and what it does not (no test run, no link).
- [x] Owned files: `scripts/check-portable.sh`, `deny.toml`, `docs/ARCHITECTURE.md`

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: an `ignore` or a licence in `deny.toml` that the owner did not approve.

Model: Sonnet. Owner-only file: **yes**, only if the job needs a cache or a longer limit; else no.
