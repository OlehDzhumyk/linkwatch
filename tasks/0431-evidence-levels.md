---
id: 0431
title: Evidence levels basic, diagnose, deep
status: todo
priority: p1
size: m
depends: 0423
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 7.2, gap G14. Owner idea 2026-12-08: settings with degrees of invasiveness.
`profile` (crates/lw-config/src/config.rs:12) sets the rate only. A level is permission, privacy
and load: `basic` no extra permission and no free text; `diagnose` adds the journal group (0423); `deep` adds load
for a limited time. Model: Opus (unit drop-in, time limit). Kind: feature.

## Done when

- [ ] `[evidence] level = "basic" | "diagnose"` (additive key, default `basic`).
- [ ] `sudo linkwatch level diagnose` writes the key and a unit drop-in with `SupplementaryGroups=systemd-journal`, then tells the person to restart; the web UI shows the command.
- [ ] `linkwatch level deep --hours N` and the web UI (token) set `deep` in a runtime file in the data dir with an end time; maximum 72 h; at the end the configured level returns by itself.
- [ ] The session records the level and each change as events (additive). `check` reports a level that is set but not met, and each missing source is "not seen".
- [ ] Test that fails on master: an `deep` runtime file with an end time in the past gives the configured level at the next start and a level change event; `diagnose` without the group gives the check item "set, not met".
- [ ] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: crates/lw-config/src/evidence.rs, src/cli/level.rs, crates/lw-check/src/evidence_level.rs, crates/lw-run/src/level_task.rs, deploy/linkwatch.service.d/**, docs/INSTALL.md, tasks/0431-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host; security review of the drop-in.
