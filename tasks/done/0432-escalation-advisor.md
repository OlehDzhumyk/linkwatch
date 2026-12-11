---
id: 0432
title: Escalation advisor: after-incident rules in the readiness advisor
status: done
priority: p1
size: m
depends: 0431,0427
branch: t3/w96-b9
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 7.3, gap G15. Owner idea 2026-12-08: "start simple; if the problem stays,
raise the level". This extends the readiness advisor (docs/ADVISOR.md,
crates/lw-check/src/readiness.rs); no second advisor. It reads the existing blinds
(`crates/lw-core/src/analyze/attribution.rs:143`). Model: Sonnet. Kind: feature.

## Done when

- [x] One pure rule in `crates/lw-core/src/advisor/escalate.rs`: at least 3 incidents in 7 days that end `inconclusive` with a blind that a step removes give one suggestion: free physical step first (existing `no_wired_path`, `wifi_power_save`), then `diagnose`, then `deep` for 48 h, then a second point or a pack for the router admin.
- [x] Codes `escalate_diagnose` and `escalate_deep`; said once, with evidence (the incidents and the blind), accepted by `[advisor] accept`.
- [x] `check`, the web UI and the run call the same rule; docs/ADVISOR.md gets the phase "after incidents".
- [x] No new verdict or cause.
- [x] Test that fails on master: 3 inconclusive incidents in 7 days with the same blind give one `escalate_diagnose` item; 2 give none; an accepted code gives none.
- [x] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-core/src/advisor/**, crates/lw-check/src/readiness.rs, docs/ADVISOR.md, crates/lw-web/src/**, src/web/ui/**, tasks/done/0432-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI; UI check and build.

## Decisions (coordinator, owner may revert), batch 9 round 2

- `[advisor] accept` knows `escalate_diagnose` and `escalate_deep`: 2 rows in `crates/lw-config/src/config/risks.rs`.
- Source of blinds for `check`, the web and the run: an optional `blinds` field in `DailyOutage` (additive, old summaries load), filled in `daily.rs` and `report_part.rs`; one input loader in lw-run gives the same input to all three surfaces.
- The run task starts from `spawn_tasks` in `crates/lw-run/src/session_run.rs` (one line).
- The playbook table is `src/web/ui/src/playbooks.ts` (task 0433): only the UI and the docs check read it.
