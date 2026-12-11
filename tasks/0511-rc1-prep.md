---
id: 0511
title: Prepare release 1.0.0-rc.1 (version, CHANGELOG, install lines, done tasks, ROADMAP)
status: done
priority: p1
size: s
depends: 0133
branch: t3/task-0511-rc1-prep
---

## Why

Task 0133 (owner decision 2026-12-09, D5): release 1.0.0-rc.1, packed as `1.0.0~rc.1`, then one
lab night, then 1.0.0. All code tasks before rc.1 are merged (0244, 0507-0510 on 2026-12-11).
`release.yml` checks that the tag equals the Cargo.toml version.

## Done when

- [x] Every workspace crate and the workspace have version `1.0.0-rc.1`; `Cargo.lock` agrees.
- [x] CHANGELOG: `Unreleased` becomes `[1.0.0-rc.1] - <date>`, a new empty `Unreleased` above it, link lines if the file has them.
- [x] README and docs/INSTALL.md install lines: `V=1.0.0-rc.1` (the `.deb` file name has the tag version `1.0.0-rc.1`; round 2: GitHub renames `~`).
- [x] Done tasks move to `tasks/done/` (tasks/README.md rule 3); `ak tasks check` passes.
- [x] docs/ROADMAP.md "Before 1.0": each line is true today, or moves to an "After 1.0" list.
- [x] docs/ROADMAP.md section 9: the real-session service RSS after task 0508.
- [x] Frozen and compat fixtures (`testdata/golden/frozen-*`, `upgrade-*`, `testdata/compat/**`) unchanged.

## How to check

`FULL=1 ak ci remote` GREEN.
