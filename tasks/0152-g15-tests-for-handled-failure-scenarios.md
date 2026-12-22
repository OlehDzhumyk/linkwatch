---
id: 0152
title: G15: real tests for the handled rows of FAILURE-SCENARIOS
status: done
priority: p3
size: m
depends: 0151
branch: t3/task-0152
---

## Why

Task 0151 linked every `tested` row of `docs/FAILURE-SCENARIOS.md` to a test named
`fs_<letter><nn>_...`. 15 rows are still `handled`: a code path exists, no test proves it.
A `handled` row can break without a failing test. Each row below needs a real test, then
status `tested`.

## Rows and batches

One delegate per batch (4–6 rows each). Model: Sonnet. Do the batches in order; they do not
depend on each other.

1. **Network facts** (adapters, `link`, `probe`, `check`): A14 DHCP lease or IP change,
   B11 two interfaces in one subnet (`check` rp_filter and gateway MAC cross-check),
   C5 probe rate per profile, C6 ISP first hop changes, C7 DNS stub resolver is skipped.
   Done: A14, B11, C7. C5 and C6: batch 3 (t3/w78-0152b3).
   C5: `fs_c05` covers the byte deltas only. The probe rate needs the paused tokio clock: add
   `tokio = { workspace = true, features = ["test-util"] }` to the dev-dependencies of `lw-run`.
   C6: `isp_loop` calls the TTL walk and writes the note in one body, so no test can give it a
   found hop without the real network. Move the part after discovery (note, `IspHop::set`,
   fingerprint) into its own function first.
   Host reads (review 0152 r2 f1): A14 and C5 read the loopback of the test host; the B11 run
   test reads host lease and ARP files for absent interfaces. No packet leaves the host.
2. **Process and operations** (`run`, `main.rs`, packaging): E1 panic in a task (supervisor
   restarts it, `task_restart` event), E2 tick loop hangs (watchdog not fed), E3 web port in
   use (monitor continues), E5 package upgrade during a session, E6 interface renamed or re-plugged.
   Batch 2 done on t3/w61-0152b2: E1, E2, E3, E5, E6.
3. **Web UI** (`src/web`, `src/web/ui`): F2 hostile SSID text, F4 many or slow SSE clients,
   F5 SSE stall (reconnect, stale badge), F6 report API errors (banner and retry),
   F7 narrow screen and live EN/UK switch. F2 already has a check in
   `static_and_status_endpoints` (no `innerHTML` in any UI module): make it a named `fs_f02_`
   test. F5–F7 are browser behaviour: if no UI test runner exists, write the cheapest
   one (a pure-function test in the UI package) and say so; do not add a new heavy dependency.
   Batch 3 done on t3/w78-0152b3: C5, C6, F2, F4. F5, F6, F7 done on t3/w87-ui
   (`src/web/ui/test/scenarios_f.mjs`, `function fs_f0N_`; the tool reads `src/web/ui/test/*.mjs`).

## Decisions

- 0152 batch 3 UI (after 0431 merges; 0431 owns `src/web/ui/**`): F5, F6, F7 as UI tests in
  `src/web/ui/test/`, the `.mjs` glob in `tools/check-scenarios.py`, then the removal of the
  `"tested"` filter. D6 and D8 stay `partial` for the owner.
- F4 row text (batch 3): a slow live client is not dropped; it skips records and gets
  `event: lagged`. The row now says what the code does and the test proves.

- Blocked (w87, 2026-12-10): with the `"tested"` filter removed, the check exits 1:
  `rows without a test fn fs_{l}NN_: D6, D8`. D6 and D8 are `partial` and stay so for the owner
  (Decision above), so the filter stays. Choice for the owner: (a) tests for D6 and D8 after their
  design decision, then remove the filter; (b) recommended: change the filter to skip only rows
  marked `partial` (a new option in `tools/check-scenarios.py` with a self-test row in
  `tools/test_check_scenarios.py`), so a new `handled` row needs a test at once.
- Owner, 2026-12-22: choice (b). The check skips only the rows with the status `partial`. The status
  is the first word of the last cell. Each other row needs a test; an unknown or empty status fails.
  D6 and D8 stay `partial`. No other row fails.
- F6 covers the report and the minutes; the compare panel has the same error row, not tested
  (`runCompare` is not exported). F7: the 390 px layout needs a browser; the row says so.

## Follow-ups

- None. The `"tested"` filter is gone (owner choice b in Decisions).

## Done when

- [x] Each row of the batch has a test whose name starts with `fs_<letter><nn>_`.
- [x] The test fails when the behaviour is wrong (check it once against a broken copy of the code).
- [x] The row status in `docs/FAILURE-SCENARIOS.md` is `tested (<module>)`.
- [x] `python3 tools/check-scenarios.py` exits 0.
- [x] The `"tested"` filter is gone from the FAILURE-SCENARIOS entry of `TABLES` in
      `tools/check-scenarios.py`: every row that is not `partial` needs a test (owner, choice b).

## How to check

`python3 tools/check-scenarios.py` and `scripts/ci.sh --docker`.

## Notes

- Rows D6 and D8 are `partial` (not `handled`): they need a design decision, not only a test.
  Leave them for the owner.
- Real code paths with `ssh lab`, namespaces or `sudo` are out of scope. Use injected clocks and
  fakes, as the store tests do.

## Triage (0595, 2026-12-22)

Still open on b841f044: `tools/check-scenarios.py:30` has the `"tested"` filter; D6 and D8 are `partial`
(`docs/FAILURE-SCENARIOS.md:78,80`). No row is `handled`.
