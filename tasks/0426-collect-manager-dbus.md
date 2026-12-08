---
id: 0426
title: After 1.0: network manager reasons over D-Bus (NetworkManager, wpa_supplicant, iwd, networkd)
status: todo
priority: p3
size: m
depends: 0423
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory N15, gap G12. After 1.0: the journal reader (0423) gives the 1.0 part.
D-Bus signals give state and reason codes without free text. A pure Rust D-Bus crate is needed.
Model: Opus (new dependency). Kind: collector.

## Done when

- [ ] Step 1: a short note on the D-Bus crate (pure Rust, maintenance, size, `cargo deny`); stop for the coordinator if it fails.
- [ ] Device state and reason of NetworkManager; disconnect reason of wpa_supplicant or iwd; link state of networkd; stored as codes with ms time; no SSID.
- [ ] Test that fails on master: a recorded D-Bus signal message of a NetworkManager device state change gives one stored state event with its reason code.
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen".
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No new `Verdict`, cause name or `HostAlertCause` value (owner 2026-12-08). No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: crates/lw-sense/src/managers/**, crates/lw-run/src/managers_task.rs, crates/lw-model/src/model/manager_event.rs, Cargo.toml, Cargo.lock, deny.toml, tasks/0426-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host; `cargo deny check`.
