---
id: 0259
title: R6i: the store keeps the data directory lock until a running compression ends (after 0256)
status: done
priority: p1
size: xs
depends: 0256
branch: t3/store-lock-until-compression-ends
---

## Why

Found by the 0256 worker by reading the code (not reproduced). After the bounded wait of `close`
(`CLOSE_COMPRESS_WAIT`, 10 s) the store releases the data directory lock while a compression may
still run. If the same session is opened again in that time, a second compression can use the same
temporary file, and a day file can be damaged or lost. The risk existed with 60 s; 10 s makes it more
likely. Real recordings are at stake, so this goes before the release.

Fix: a new open must not start a compression of a file that a running one still writes (keep the
lock until the compression ends, or give each run its own temporary file and rename only a
complete result). A test: close returns after the bound while a compression is blocked, a new open
of the same session starts; after both end, every day file is complete (`.jsonl.gz` that reads
back, or the `.jsonl`), and no temporary file is left.

Model: Sonnet. Kind: behaviour change (store).

## Done when

- [x] The test fails on master and passes after the fix; full CI passes; no golden change.

## How to check

Device CI (task 0248).
Files you own: `crates/lw-store/src/**`, `CHANGELOG.md`, `tasks/done/0259-*.md`.

