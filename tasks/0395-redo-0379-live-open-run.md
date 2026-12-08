---
id: 0395
title: redo of 0379: live open-run per path
status: in-progress
priority: p2
size: s
depends: 0379
branch: t3/w15-0379
---

## Why

Task 0379 had review rounds 1 and 2 on an old branch. The owner decided a redo on a new
branch from master (per-path open-run API field). ak records at most 2 review rounds per task,
so the redo branch gets its review and merge under this id (agent-kit advice, ak task 0199).
The old musts of 0379 are closed by `ak review verify` against t3/w15-0379.

## Done when

- [ ] t3/w15-0379 merged with a review of its head.
- [ ] Owned files: CHANGELOG.md, crates/lw-live/src/lib.rs, crates/lw-live/src/open_run.rs, crates/lw-run/src/tick.rs, crates/lw-run/src/tick/open_run.rs, crates/lw-web/src/demo.rs, src/web/ui/dist/live.js, src/web/ui/dist/locale_en.js, src/web/ui/dist/locale_uk.js, src/web/ui/dist/now.js, src/web/ui/src/api/IfaceStatus.ts, src/web/ui/src/api/OpenRun.ts, src/web/ui/src/api/RunOrigin.ts, src/web/ui/src/live.ts, src/web/ui/src/locale_en.ts, src/web/ui/src/locale_uk.ts, src/web/ui/src/now.ts, src/web/ui/test/views.mjs, tasks/0379-now-view-open-runs-only-for-verdict-paths.md, testdata/compat/api-fields.txt

## How to check

The CI on the merged master is green. The review of t3/w15-0379 is recorded for 0395.
