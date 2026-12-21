---
id: 0555
title: Store path lines and MAC-form interface names out of INFO and WARN
status: done
priority: p2
size: m
depends: 0552
branch: t3/task-0555
---

## Why

Review 0552 r1 f1, f8 and report 0552 (open points). Some INFO and WARN lines print a session directory path (data dir and point slug). `claim.rs:76` "store: compressed day file" runs every day for every stream and is the most frequent line with the point. Interface names in the `wlx<MAC>` form reach the journal with the MAC.

## Done when

- [x] These lines log the stamp of the directory plus the file name at INFO and WARN; the full path stays at DEBUG: `crates/lw-store/src/claim.rs:62,67,76,77`, `recover.rs:190,205,207,248,250`, `writer.rs:467`, `evidence/index.rs:33`, `evidence/head.rs:38`, `evidence/mod.rs:178`, `retention/scan.rs:111`, `crates/lw-session/src/evidence/report_part.rs:156`, `crates/lw-run/src/level_task.rs:168`.
- Moved to task 0556 (coordinator, round 2): interface names in the MAC form are logged by their alias (`lw-model` `iface_alias`) at INFO and WARN.
- [x] A test per group: a session id with a point, a captured INFO/WARN line holds no point (no MAC: task 0556). A test for `crates/lw-session/src/lib.rs:118` and `live.rs:162`.
- [x] Owned files: `crates/lw-store/src/claim.rs`, `crates/lw-store/src/recover.rs`, `crates/lw-store/src/writer.rs`, `crates/lw-store/src/evidence/index.rs`, `crates/lw-store/src/evidence/head.rs`, `crates/lw-store/src/evidence/mod.rs`, `crates/lw-store/src/retention/scan.rs`, `crates/lw-session/src/evidence/report_part.rs`, `crates/lw-session/src/lib.rs`, `crates/lw-session/src/live.rs`, `crates/lw-run/src/level_task.rs`, `CHANGELOG.md`

## How to check

Full CI on the CI host. `ak ratchet check`. No golden change. Model: Opus (privacy path).
