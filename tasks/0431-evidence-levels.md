---
id: 0431
title: Evidence levels basic, diagnose, deep
status: done
priority: p1
size: m
depends: 0423
branch: t3/w73-0431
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

## Decisions

- Spec: docs/design/evidence-levels.md (owner approved). Only `crates/lw-config/src/evidence.rs`
  maps a level to its sources (`Sources` trait: an inherent impl on `lw_model::EvidenceLevel` is
  not allowed in lw-config by the orphan rule).
- `why = config` exists in the event but the run does not write it now: the config key changes
  only with a restart, and a restart writes `start`.
- `check` reads the last `evidence_level` event of the running session (a session with a heartbeat
  in the last 60 s, or 3 heartbeat periods, and no summary). New line: key changed, service not
  restarted gives `WARN ... diagnose: set, not met (linkwatch not restarted)` with the restart
  command. No event yet gives `INFO ... not recorded yet`.
- `linkwatch level diagnose|basic` refuses a config with an inline table, dotted key, two
  `[evidence]` tables, or `[evidence]` without a `level` line: it does not guess.
- A `deep` request on low disk is deleted without an event when the level does not change.
- `level basic|diagnose --hours N` ignores `--hours`.
- Files outside the brief list (each needed to compile): `src/main.rs` (`enum Cmd` is there, not
  in `src/cli/mod.rs`), `crates/lw-config/Cargo.toml` and `Cargo.lock` (chrono, serde_json),
  `crates/lw-store/src/compat_tests.rs` (the new variant), `crates/lw-run/src/tests/fs_network_facts.rs`
  and `crates/lw-run/src/tick/hop.rs` (the new `Ctx` field).
- `crates/lw-model/src/model.rs` was at the 500-line limit: two blank lines removed and two `use`
  lines merged, so the change there is not only added lines.
- The web UI part is done (System tab, EN and UK, dist), although one brief line said "No dist":
  the later brief line and the owned-file list ask for it. A UI review by the owner is still open.

## Follow-ups

- The `deep` packet trace waits for task 0226.
- UI: owner review of the System tab level section (layout and texts).
