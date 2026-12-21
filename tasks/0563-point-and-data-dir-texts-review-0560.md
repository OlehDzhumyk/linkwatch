---
id: 0563
title: The last point value and data directory texts
status: doing
priority: p1
size: xs
depends: 0560
branch: t3/task-0563
---

## Why

Report 0560 and review 0560 r1.

## Done when

- [ ] `crates/lw-run/src/control.rs:197`: the WARN line does not show the point value of `control.json`.
- [ ] `src/cli/evidence.rs:32`: the CLI error does not show the data directory.
- [ ] `crates/lw-store/src/meta.rs:82`: the error for a too long session name does not show the name (review f2).
- [ ] The data dir hint text is one constant (review f1).

## How to check

Each line has a test that fails on the base. Full CI on the CI host. No golden change.
