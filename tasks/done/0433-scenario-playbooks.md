---
id: 0433
title: Scenario playbooks and the I-have-this-problem entry
status: done
priority: p1
size: m
depends: 0432
branch: t3/w96-b9
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 7.4, gap G16. Owner goal: prepared steps for about 90 % of home scenarios.
The claim is not measured; only the fault lab (docs/FAULT-LAB.md, after 1.0) can score it.
Model: Sonnet. Kind: docs and UI.

## Done when

- [x] `docs/PLAYBOOKS.md`: the 10 playbooks of the design (symptom, FAILURE-SCENARIOS rows, steps level by level, physical step, when and to whom to send the pack).
- [x] The web UI entry "I have this problem" shows the same steps with the current state (level, cable path, readiness), EN and UK; one typed table is the source for the UI and the docs check.
- [x] No new verdict or cause.
- [x] Test that fails on master: a check fails when a playbook names a FAILURE-SCENARIOS row or an advisor code that does not exist; a `node --test` case of the step picker shows `diagnose` next when `basic` is met and the cable path exists.
- [x] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: docs/PLAYBOOKS.md, crates/lw-core/src/advisor/playbooks.rs, crates/lw-web/src/**, src/web/ui/**, tasks/done/0433-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI; UI check and build.
