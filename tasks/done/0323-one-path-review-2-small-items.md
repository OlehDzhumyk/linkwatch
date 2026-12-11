---
id: 0323
title: "One-path small items of architecture review 2: one predicate, page codes, test harness"
status: done
priority: p3
size: xs
depends: 0319
branch: t3/task-0323
---

## Why

Architecture review 2 (`.git/handover/1-0-arch-review-2.md`), should 4, 5, 6 and nits.

## Done when

- [x] One `Episode::is_one_path_beyond_router()` for incident_rows.rs:82 and compare/one_path.rs:38.
- [x] now.ts `LAYER_CODES`: the page reads `router_not_excluded` from the report response (headline
      decides), or a test keeps the list equal to `verdict::one_path::headline` codes.
- [x] one_path_evidence.rs: the hand loop at the merge-gap test uses `run_full`; stale doc lines fixed.
- [x] `one_path_uk` returns `Option`; the four `single_*` codes are listed once.
- [x] Nits: `OutagePaths` computed explicitly (no default). Not done: `debounce_ticks` given to
      `OpenEp` once (`IfAcc` comes from `or_default()` in six places; each would need the options).
- Not here (gate file, owner): release.yml Cargo version `sed` copied from deb-version.sh.

## How to check

`sh scripts/verify-changed.sh`; UI: `npm run check && npm run build`, commit `dist`.

## Notes (lead, 2026-12-06)

- `LAYER_CODES`: the second option (a test in `lw-support-report` `catalog_tests.rs` keeps the
  list equal to the one-path headline codes, and checks that each code without the caveat is
  the plain layer code); a report field would change what the page compares for evidence codes.
- The merge-gap test now uses `run_full`; `Outcome` carries the live gateway evidence, so the
  debounce check stays, and the offline cause of the new outage is checked too.

## Review (second family, gemini-4-neon, 2026-12-06)

Round 1: safe, confidence high. Nit applied: the `LAYER_CODES` test checks that every verdict
one path can prove ends with the router caveat and has a `single_` code, and no other does.
