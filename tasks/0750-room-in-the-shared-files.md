---
id: 0750
title: "Before the collectors: room in the files that each collector changes"
status: done
priority: p1
size: m
depends: 
branch: t3/task-0750
---

## Why

Architecture review 15 (2026-12-23). Proposal of the coordinator. Accepted by the owner, 2026-12-23. Starts after the pause.
Each new event kind or field changes `model.rs` (493 lines), `evidence/redact.rs` (476), `lw-run/src/lib.rs` (475) and `guest_view.rs` (447). The limit is 500.
Kind: refactor (no golden file changes, no change of any output).

## Done when

- [x] `EventKind` lives in `crates/lw-model/src/model/event_kind.rs`; its users do not change their imports.
- [x] The bundle rules of records and of events are two files. The guest rules of records and of events are two files.
- [x] Each file that a new event kind changes has at least 100 free lines (`wc -l` before and after in the report).
- [x] No golden file, no compat list, no ts-rs binding and no bundle output changes. `git diff` shows moves only, no new rule.

## How to check

Full CI on the CI host; the local-Docker check with the private sessions.

Files you own: `crates/lw-model/src/model.rs`, new `crates/lw-model/src/model/event_kind.rs`, `crates/lw-store/src/evidence/redact.rs`, new files in `crates/lw-store/src/evidence/redact/`, `crates/lw-web/src/api/guest_view.rs`, new files in `crates/lw-web/src/api/guest_view/`, `crates/lw-run/src/lib.rs`, `docs/ARCHITECTURE.md`, `ratchet-baseline.toml`, `tasks/0750-*.md`
