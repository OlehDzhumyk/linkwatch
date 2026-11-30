---
id: 0151
title: G15: link FAILURE-SCENARIOS rows to tests by id and enforce it
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

`docs/INCIDENT-ATTRIBUTION.md` §7 names one test per scenario (`fn a01_…`), and
`tools/check-scenarios.py` enforces it. `docs/FAILURE-SCENARIOS.md` (59 rows) states "tested (module)"
in prose, so a row can say tested after its test is gone. 19 rows are `handled` with no test.

## Done when

- [ ] Every `tested` row of FAILURE-SCENARIOS has a test whose name starts with `fs_<letter><nn>_`
      (ids collide with INCIDENT-ATTRIBUTION, so the `fs_` prefix is required), by renaming or adding
      a thin test that names the existing behaviour.
- [ ] `tools/check-scenarios.py` reports 42 or more rows with a test for FAILURE-SCENARIOS.
- [ ] The FAILURE-SCENARIOS entry in `TABLES` is switched to enforced only for rows marked `tested`
      (extend the checker: a `status` column filter), and CI passes.
- [ ] No test logic changes in this task: renames and new thin tests only (refactor kind).

## How to check

`python3 tools/check-scenarios.py` and `scripts/ci.sh --docker`.

## Notes

Rows `handled` (19) become a follow-up task: add real tests, 4–6 rows per task, Sonnet.
