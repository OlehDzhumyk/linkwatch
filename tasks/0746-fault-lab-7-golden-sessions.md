---
id: 0746
title: "Fault lab 7: lab sessions as golden fixtures"
status: blocked
priority: p3
size: s
depends: 0745
branch:
---

## Why

A golden file keeps what the program said. With the truth beside it, it also keeps what is correct.
Specification: [docs/design/fault-lab.md](../docs/design/fault-lab.md), section 8. No work before the pause ends and before the owner accepts the draft.

## Done when

- [ ] At most 6 new folders `testdata/golden/lab-<id>/`: N1, N3, N4, H1, M1, Q2, each with its `truth.jsonl`. Only sessions that the scorer calls right.
- [ ] A test reads `truth.jsonl` in each golden folder that has one and checks `accept`. Folders without one stay as they are.
- [ ] Test: change the cause in a copy of a lab folder and run the update with `LINKWATCH_UPDATE_GOLDEN=1`. The truth test stays red. A test that compares only the snapshot is green there, so it is not sufficient.
- [ ] `git diff` shows no change in an old golden folder. The commit has the trailer `Golden-change:`.
- [ ] The folders have no host name, no user name and only documentation addresses.
- [ ] `testdata/golden/README.md` says how to add a lab session, and how it differs from the scenarios of task 0657.

## How to check

Full CI on the CI host, and `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`.

Files you own: `testdata/golden/lab-*/**` (new), `testdata/golden/README.md`, one new test file in `crates/lw-session/src/analysis_tests/`, `tasks/0746-*.md`
