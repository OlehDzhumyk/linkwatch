---
id: 0608
title: "`analyze .` in a closed current folder does not report on the data folder"
status: done
priority: p2
size: s
depends: 0606
branch: t3/task-0608
---

## Why

Review 0606 r1 (`reviews/2026-12-22-0606-claude-opus-5-6-r1.md`), confirmed from the code, not run. In a current folder that the user cannot search, `.` is no folder for the probe, so `session_dir` joins it to the data folder. `analyze`, `compare` and `support-report` then give an empty report with exit 0. `..` gives the parent of the data folder. An empty argument does this in every current folder, and `x/..` when `<data>/x` exists. An empty report with exit 0 is a false success.

## Done when

- [x] A relative argument that has a `..` part, or no normal part, is never joined to the data folder. `.` and `..` in a closed folder give "permission denied", an empty argument gives "not found", all with exit 1.
- [x] `sess`, `sess/`, `./sess`, absolute paths and a closed data folder keep their result and exit code.
- [x] f1: the comment of `named` in `src/cli/evidence.rs` is true. f2: a row for a closed real session folder with the exact name of a bundle. f4: the exact path of `target("new")` is asserted again.

## How to check

Rejects: `analyze ""` gives exit 0, or `./sess` with a session under the data folder changes its result. Table rows for `.`, `..`, empty and `x/..` for each of the three commands.
Not part of this task: `analyze .` in an open folder without `meta.json` (a session that lost its `meta.json` can be analysed today).
