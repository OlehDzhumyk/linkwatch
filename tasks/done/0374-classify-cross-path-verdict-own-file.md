---
id: 0374
title: "classify: the cross-path verdict moves to its own file (pure move)"
status: done
priority: p1
size: s
depends:
branch: t3/task-0374
---

## Why

Architecture review 10 f3 (2026-12-07): `crates/lw-core/src/classify.rs` has 452 of 500 lines. Tasks
0371 and 0372 of wave 8 add to the classifier. Move first, so neither stack breaks the file limit.

## Done when

- [x] `takes_part_in_verdict` up to and including `beyond_router` (about lines 321-449) and their private
      helpers move to `crates/lw-core/src/classify/cross_path.rs`. `classify.rs` re-exports the public
      items (`pub use cross_path::{...}`), so no caller changes.
- [x] No code change in the moved items (doc comments may update their links). No test change.
- [x] `classify.rs` is under 340 lines. No golden file changes. Full CI passes.

## How to check

`git diff --stat` shows only `classify.rs`, `classify/cross_path.rs`, this task file; `ak ci remote` GREEN.
