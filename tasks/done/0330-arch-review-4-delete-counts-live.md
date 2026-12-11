---
id: 0330
title: verdict: delete Counts.live; read one_path.live (arch review 4 should 5)
status: done
priority: p2
size: s
depends:
branch: t3/task-0330-on-base
---

## Why

Architecture review 4 (`.git/handover/1-0-arch-review-4.md`, 8/10, no must) after 0237, 0325, 0287, 0327 part 1.
Should 5: `crates/lw-core/src/verdict/mod.rs:124` `Counts.live: bool` holds the same fact as
`counts.one_path.live.is_some()`. The two can disagree; verdict/tests.rs:638-644 already builds
`live: false` with `one_path.live: Some(..)`. Nit: `one_path.rs:40` holds "live verdict == v" by a
`debug_assert` only; `says` can take no `v` when `live` is set. Also review 3 should 4:
classify.rs:303 `== 1` against `MIN_COMPARABLE_PATHS` (:319, :329).

## Done when

- [x] `Counts.live` is gone; all readers use `one_path.live.is_some()`.
- [x] `OnePath::says` cannot get a `v` that differs from the live verdict (by type, not assert).
- [x] classify.rs uses one named constant for the one-path count.
- [x] Verdict logic: a second-family review (gemini-4-neon). No golden change.
- [x] Owned files: `crates/lw-core/**`, `tasks/done/0330-*.md`

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`; verdict tests stay at most 800 lines.
