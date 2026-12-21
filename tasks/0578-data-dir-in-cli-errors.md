---
id: 0578
title: CLI errors do not show the data directory (mark, level, calibrate)
status: done
priority: p3
size: xs
depends:
branch: t3/task-0578
---

## Why

Review of 0563: `src/cli/mark.rs`, `src/cli/level.rs` and `src/cli/calibrate.rs` still print the data directory path in errors.

## Done when

- [x] No error of these three commands shows the data directory path. Use `lw_store::session_id::WHICH_DATA_DIR`.

## How to check

A test of each error text fails on the current code.
