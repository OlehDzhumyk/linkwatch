---
id: 0205
title: W3: the line-cap seed parses only what it needs, keeps hop notes and has a safe end (review 4)
status: done
priority: p2
size: s
depends: 0202
branch: t3/task-0205-line-cap-seed
---

## Why

Opus review 4, quality 6, 7 and architecture 3, 4.

1. `session/mod.rs` `seed_hop` fully parses every line the cap left out, on every web request (30
   days, 2 paths: about 2.2M extra lines on the Pi). Parse a light struct (`run`, `seq`, `isp.ok`,
   note text) or fold the state into the `count_days` pass.
2. The seed runs only when samples were cut: dropped notes are lost when only events are capped.
3. It stops at the first sample whose `(seq, run)` equals the first kept one; if not found it reads
   the whole file and seeds kept samples too. Stop on a bound that cannot be missed.

Model: Sonnet. Kind: performance and bug fix.

## Done when

- [x] Tests for items 2 and 3 fail on master. The seed pass does not build full records (shown). No golden change.

## How to check

`TARGET_VOLUME=lw-target-0205 scripts/ci.sh --docker`.
Files you own: `src/session/**`, `CHANGELOG.md`, `tasks/done/0205-*.md`.
