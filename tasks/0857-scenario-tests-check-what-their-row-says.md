---
id: 0857
title: "The scenario tests check what their row says, and a silent collector has a row and a test"
status: todo
priority: p1
size: m
depends: 0856
branch:
---

## Why

Audit of 2026-12-25, A3, A10, A12. `tools/check-scenarios.py` checks only that a test with the name exists. Six rows are green without a test of their sentence. A collector that reads nothing for days has no agreed result; it must have one before the recording 0755.

## Done when

- [ ] A12 (Wi-Fi with a busy channel): a real test with a neighbour network, a busy share and a positive retry rate.
- [ ] A10 and A18: the `fs_` name is on the test that checks the row (the poll window; the tolerance).
- [ ] B4 (the 80 % rule), D3 (`critical_free_bytes`), E4 (the name of the field and exit code 2): one more assertion each.
- [ ] A collector that fails at the start, stops later, or has no right: one `fs_` test each. The session says it with `reader_state`, and no text calls it "good".
- [ ] C13 (own probes and collectors load the line or the host at the same time): one `fs_` test, or the row stays partial with the task that closes it (0760).
- [ ] D6, D8, D13 to D15, E8, F8, F9: the test that exists has its `fs_` name, after a check that it proves the row.
- [ ] Each new assertion is red with a named mutation of the code. A test that finds a real defect: stop and report; do not change the product code here.

## How to check

The tests, each red with its mutation; `python3 tools/check-scenarios.py`; the checks of AGENTS.md "Verifying". No golden change.
