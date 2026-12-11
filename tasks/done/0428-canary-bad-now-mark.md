---
id: 0428
title: Bad-now mark (web UI, CLI, API) makes a note event and an evidence bundle
status: done
priority: p1
size: s
depends: 0427,0429
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 3 step 6, gap G4.
A canary user notices a bad moment ("the call froze now"). Today there is no way to mark it.
Model: Sonnet. Kind: feature. UI chain after 0429.

## Done when

- [x] A "bad now" button in the Now view, `POST /api/mark` (token needed), and `linkwatch mark [--note TEXT]`.
- [x] The mark writes a note event (length limited; the note text goes only to the `admin` pack) and asks for an evidence bundle around that time (0427).
- [x] The report lists marks next to incidents. The lookup "bad tick near this time" is one pure function in `crates/lw-core/src/analyze/marks.rs` (no verdict change).
- [x] Test that fails on master: a mark at a time with no bad tick gives the line "linkwatch saw no fault at this time" (EN and UK); a mark inside an incident names that incident.
- [x] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-web/src/**, src/web/ui/**, src/cli/mark.rs, crates/lw-run/src/mark_intake.rs, crates/lw-core/src/analyze/marks.rs, tasks/done/0428-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI; UI check and build.
