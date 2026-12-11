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

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 7.2, gap G14. Owner idea 2026-12-08: settings with degrees of invasiveness.
`profile` (crates/lw-config/src/config.rs:12) sets the rate only. A level is permission, privacy
and load: `basic` no extra permission and no free text; `diagnose` adds the journal group (0423); `deep` adds load
for a limited time. Model: Opus (unit drop-in, time limit). Kind: feature.

## Done when

- [x] `[evidence] level = "basic" | "diagnose"` (additive key, default `basic`).
- [x] `sudo linkwatch level diagnose` writes the key and a unit drop-in with `SupplementaryGroups=systemd-journal`, then tells the person to restart; the web UI shows the command.
- [x] `linkwatch level deep --hours N` and the web UI (token) set `deep` in a runtime file in the data dir with an end time; maximum 72 h; at the end the configured level returns by itself.
- [x] The session records the level and each change as events (additive). `check` reports a level that is set but not met, and each missing source is "not seen".
- [x] Test that fails on master: an `deep` runtime file with an end time in the past gives the configured level at the next start and a level change event; `diagnose` without the group gives the check item "set, not met".
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-config/src/evidence.rs, src/cli/level.rs, crates/lw-check/src/evidence_level.rs, crates/lw-run/src/level_task.rs, deploy/linkwatch.service.d/**, docs/INSTALL.md, tasks/done/0431-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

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
- Review r1 f1: without `--config`, `linkwatch level` loads `/etc/linkwatch/linkwatch.toml` when it
  exists. `--data-dir` wins only when it differs from the built-in data dir: `main.rs` does not
  pass the flag, so an explicit `--data-dir` equal to the built-in one does not override the file.
- Review r1 f2: no test: the symlink swap is a race inside `write_runtime` that a test cannot
  place. The fix is `fchown` on the open file.
- Review r1 f3: inside the service start check the level item is INFO ("this run records the
  level in force in its events"); the run writes its own level event.
- Review r1 f5: only the span rule (`until - set_at` at most 72 h) is added. A rule `now < set_at`
  would end `deep` on a clock step back, against design §8 row 5 (the 72 h CLOCK_BOOTTIME limit).
- Review r1 f9 (batch 3, smallest fix): the host and scan sleeps end when the period in force
  changes (`sleep_blocking_while`, polled with the stop every 200 ms), so `deep` takes effect at
  once. The Wi-Fi station poll already retimes each round (`follow_level`).
- Review r1 f5 (batch 3, smallest fix: no code). The span rule above already makes a hand-written
  file end within 72 h of `set_at`, across restarts. The rest needs a boot stamp that survives a
  restart, in `RuntimeFile` (crates/lw-config, not in the batch 3 files); a rule `now < set_at`
  stays refused (design §8 row 5).

## Follow-ups

- The `deep` packet trace waits for task 0226.
- UI: owner review of the System tab level section (layout and texts).
- Review r1 f5: the 72 h CLOCK_BOOTTIME count starts again after a service restart (process memory).
  The span rule caps a hand-written file; a persisted boot stamp would close the rest.
