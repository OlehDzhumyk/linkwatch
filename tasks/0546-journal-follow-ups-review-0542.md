---
id: 0546
title: Journal follow-ups from review 0542: addresses at INFO, place names, journald multi-line, real-path test
status: todo
priority: p2
size: s
depends: 0542
branch:
---

## Why

Review 0542 r1 (`reviews/2026-12-20-0542-claude-opus-5-5-r1.md`) and the NOT DONE of the 0542 report. The journal still holds addresses and place names at INFO, and multi-line text loses its level.

## Done when

- [ ] The ISP hop address and the gateway address in `crates/lw-sense/src/probe/mod.rs:172,190,195,204` are at DEBUG. The pairing-code prefix in `crates/lw-web/src/pairing_routes.rs:254` is at DEBUG. The panic text in `crates/lw-run/src/heavy_queue.rs` and `crates/lw-web/src/api/build_thread.rs` holds no address.
- [ ] "switching to a new session" and the session-stopped ERROR line show the session time stamp, not the point or label (`crates/lw-run/src/lib.rs:207,372`, `log/panic.rs:25`).
- [ ] Under journald every line of a multi-line text has a level prefix, or the text is one line (`src/journal_log.rs:35`, `crates/lw-run/src/log/panic.rs:39`).
- [ ] `under_journald` compares `JOURNAL_STREAM` device and inode with `fstat` of stdout (`src/journal_log.rs:22`).
- [ ] A test builds the logger through `init_logging`, not a copy, and a fixture session through the tick path fails when the `StateChange` emit is removed (`crates/lw-run/src/log/tests.rs`).
- [ ] Repeat state: an interface that goes away resets its entry (`crates/lw-run/src/log/repeats.rs:21`).
- [ ] Owned files: `crates/lw-sense/src/probe/mod.rs`, `crates/lw-web/src/pairing_routes.rs`, `crates/lw-run/src/heavy_queue.rs`, `crates/lw-web/src/api/build_thread.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-run/src/log/**`, `src/journal_log.rs`, `src/main.rs`, `CHANGELOG.md`

## How to check

Full CI on the CI host. `--no-default-features` passes.
