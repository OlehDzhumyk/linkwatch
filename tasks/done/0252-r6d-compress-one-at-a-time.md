---
id: 0252
title: R6d: old day files are compressed one at a time, not all at once (review 6, before the release)
status: done
priority: p1
size: xs
depends:
branch: t3/task-0252-implementation
---

## Why

Opus review 6, quality item 4; checked by the coordinator. 0218 set `compress_old = true` in the packaged
config. `writer.rs:199-206` starts one `spawn_blocking` level-6 gzip per old file with no limit
(`spawn_compress`, `writer.rs:362`), and midnight rotation gzips all streams at once. Failing input: a
resumed 7-day session with about 5 streams starts about 35 gzip jobs with the first ticks; on a small
host this makes overrun ticks and observer incidents (the product blames its own host).
Fix: one compression at a time (a queue or a semaphore of 1); keep level 6 unless a measure says
otherwise. A test shows that at most one compression runs. CHANGELOG: fix the word "again" in the
0218 line (the packaged value was never true before). Release candidate 0244 then watches one start
and one midnight on the copied session.

Model: Sonnet. Kind: behaviour change (store).

## Done when

- [x] A test fails on master (more than one compression at once) and passes after the fix. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0252 scripts/ci.sh --docker`.
Files you own: `crates/lw-store/src/**`, `CHANGELOG.md`, `tasks/done/0252-*.md`.

