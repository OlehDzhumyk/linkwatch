---
id: 0560
title: The last known journal lines with a MAC, a data directory or a point name
status: done
priority: p1
size: s
depends: 0556
branch: t3/task-0560
---

## Why

Report 0556 and review 0556 r1. These lines were in files that 0556 did not own.

## Done when

- [x] `crates/lw-run/src/session_run.rs:281`: the journal line of the network note has the interface alias. The stored note keeps the name.
- [x] `crates/lw-notify/src/on.rs:173`: the alert key in the journal has no raw interface name.
- [x] `crates/lw-web/src/pairing_routes.rs:188`: no data directory at WARN.
- [x] `crates/lw-run/src/lib.rs:326`: the error names the setting, not the point value.
- [x] Two MAC-form adapters of one kind have different aliases in the journal (review f1), or the limit is in the CHANGELOG. (The limit is in the CHANGELOG.)
- [x] `analyze` errors at `src/cli/reports.rs:16` and `:26` show no data directory (review f2).

## How to check

Each line has a test that fails on the base. Full CI on the CI host. No golden change. Model: Opus (privacy path).
