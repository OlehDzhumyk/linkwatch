---
id: 0323
title: "One-path small items of architecture review 2: one predicate, page codes, test harness"
status: todo
priority: p3
size: xs
depends: 0319
branch:
---

## Why

Architecture review 2 (`.git/handover/1-0-arch-review-2.md`), should 4, 5, 6 and nits.

## Done when

- [ ] One `Episode::is_one_path_beyond_router()` for incident_rows.rs:82 and compare/one_path.rs:38.
- [ ] now.ts `LAYER_CODES`: the page reads `router_not_excluded` from the report response (headline
      decides), or a test keeps the list equal to `verdict::one_path::headline` codes.
- [ ] one_path_evidence.rs: the hand loop at the merge-gap test uses `run_full`; stale doc lines fixed.
- [ ] `one_path_uk` returns `Option`; the four `single_*` codes are listed once.
- [ ] Nits: `OutagePaths` computed explicitly; `debounce_ticks` given to `OpenEp` once.
- [ ] Not here (gate file, owner): release.yml Cargo version `sed` copied from deb-version.sh.

## How to check

`sh scripts/verify-changed.sh`; UI: `npm run check && npm run build`, commit `dist`.
