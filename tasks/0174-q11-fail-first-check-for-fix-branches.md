---
id: 0174
title: Q11: spec for a fail-first check, so a fix test must fail on the old code
status: todo
priority: p2
size: s
depends: 0159
branch:
---

## Why

Class "a test does not prove the fix" (task 0158 correct pass, 2026-12-02). Seen 3 times:
- task 0147: the test `an_outage_seen_after_the_hold_alerts_as_a_host_stall` pinned the defect it
  should have caught;
- task 0163 item 3: `the_hop_memory_survives_a_restarted_tick_loop_in_the_same_run` cannot fail
  for the defect it names (own `RwLock`, calls `merge`);
- task 0155 coordinator note: the agent did not run the new rows against the old code.

What exists: the `Rejects:` line of the brief (task 0159 item 3, prose in the brief, checked by
the coordinator) and task 0111 (cargo-mutants, p3, runs on core files only; both defects above
are in `crates/lw-run/src/tick`, outside `lw-core`). Highest level that can encode the class: a gate that
runs the new tests against the old source. This is a new mechanism, so the plan-depth rule
applies: a spec first, then the owner's yes (HANDOFF "Needs owner"). Start after 0159, so the
`Rejects:` line has run on a few branches, (owner, 2026-12-02: checks born from review may start now).
Model: Sonnet for the spec. Kind: spec, then tooling.

## Done when

- [x] Spec in this file: two options with Docker minutes measured on one real fix commit (for
      example `d456ae7`): (a) widen the `--in-diff` scope of 0111 to the root crate; (b) a script
      that checks out the parent's non-test files, keeps the new test files, runs the changed tests,
      and requires at least one failure.
- [x] The report says how many past fix commits (the 0140-0155 fixes) each option catches. Count
      the two defects above and name any false alarm.
- [x] Recommendation and the cost per branch. The owner decides; no code before the yes.

## How to check

`python3 tools/tasks.py check` passes. No code change in this task.
Files you own: `tasks/0174-*.md`.

## Spec (2026-12-02, measured; no code is written)

### What the gate must prove

A fix branch must carry a test that fails on the old source. Today the claim is a box in the task
file ("fails without the fix") that nobody checks by machine.

The unit is a **branch**: from its merge base with `master` to its head. A fix branch often
commits the failing test first and the fix next (task 0162: `d69c012`, then `d456ae7`). On the
single commit `d456ae7` no test file changed, so a per-commit check sees no test.

### How the measurement ran

- Dev image `deskd-dev-check`, own volume `lw-target-0174`, all runs in Docker, nothing on `lab`.
- `cargo-mutants` is not in the image. It was installed with `cargo install --locked` into the
  volume (about 2 minutes once).
- Scratch scripts stayed outside the repo. Trees came from `git archive`, with new file times
  (without that, cargo trusts an old build and gives a wrong result).
- The host was loaded by other sessions (load average 16-35). Read minutes as an upper bound.
- Sample: the 11 merged branches of tasks 0140-0155 that changed `.rs` files (0144, 0151, 0152
  add gates or tests, not a fix), plus 0162 and 0163. Branch 0147 also holds 0148 and 0149.

### Option A: widen `--in-diff` of 0111 to the root crate

Command: `cargo mutants --workspace --in-diff <diff of the branch>`. A plain `cargo mutants` at the
root tests only the root package, and it skipped `lw-core`; `--workspace` covers both.
It mutates the changed lines and runs the whole test suite per mutant. A mutant that no test
kills ("missed") means no test pins that line.

| Run (measured) | Mutants | Missed | Docker wall time |
|---|---|---|---|
| 0162 branch (`d456ae7` with its test and refactor commits) | 25 | 4 | 7 min |
| 0147 fix `3f7cee5` | 5 | 1 | 3 min |
| 0153 hop memory `e335404` | 17 | 3 (2 more timed out: counted as caught) | 7 min |
| 0141 `41c3a66` (the commit with the 0147 test) | 20 | 5 | 6.5 min |

Per mutant: 9-50 s build and 3-20 s tests. Baseline build: 24-86 s. Mutant counts of the other
branches (list only, not run): 123, 41, 19, 21, 2, 16, 14, 56, 64, 94, 22 (0140 to 0155), 55
(0163). Median 25. At about 17 s per mutant the median branch costs 7-8 min, and 0140 (123)
about 35 min. All 13 branches would cost about 2.8 hours of Docker.

What the missed mutants showed:
- 0162: all 4 are old conditions on lines that the fix touched (`total_net_incidents > 0`, a
  `!` on the DOCSIS note flag). The new logic (`IspStamps`, `isp_line_ask`) was fully killed.
  The 4 are noise.
- 0147 fix: `v == held` to `!=` in `OverrunHold::verdict` survives. A real gap: no test uses a
  different verdict on a late tick after the hold.
- 0153: `tick_loop` replaced by `Ok(())` survives, and so does `isp_loop`. No test drives the
  live loop, so a test that claims "survives a restarted tick loop" cannot be about the loop.
  This is the defect of 0163 item 3.
- 0141 `41c3a66`: `alert_on_verdict` replaced by `()` survives (the alert wiring has no test).

### Option B: script that runs the new tests on the old source

Design (a prototype of about 110 lines ran on all branches):
1. Base = merge base of `HEAD` and `master`. Copy the head tree to a scratch directory.
2. Every changed non-test `.rs` file comes back from the base (an added file is removed).
   `Cargo.toml` and `Cargo.lock` come from the base too.
3. Test files stay from the head. Test file = `tests.rs`, `tests/**`, `*_tests.rs`. Test data
   (`testdata/**`) stays from the head.
4. Variant B+: in a non-test file, the inline `#[cfg(test)] mod x { ... }` block comes from the
   head, and the rest comes from the base. Tests of the 0147 and 0163 defects are inline.
5. Select the tests: each `#[test]` function that holds a changed line. If none is found, use the
   module path of the file.
6. Run `cargo test --locked -p <packages> -- <names>`.
7. Result: at least one failing test = pass. All pass = STOP ("the new tests prove no fix").
   Build error = try B without inline blocks; if it still fails, STOP ("cannot judge"). No test
   changed = STOP. Print the tests that pass on the old code, as information.

Measured on the 13 branches (cargo build 26-126 s, median 40 s; tests under 1 s; Docker wall
27-129 s on a warm volume):

| Branch (task) | A: mutants | B (files only) | B+ (inline blocks too) | Tests failing / passing on old code |
|---|---|---|---|---|
| 0140 | 123 | pass | build error (inline test calls a new function) | 5 / 3 |
| 0141 | 41 | pass | pass | 2 / 3 |
| 0142 | 19 | pass | pass | 1 / 0 |
| 0143 (perf) | 21 | STOP, no test ran (perf tests are `#[ignore]`) | build error | 0 / 0 |
| 0145 (nits) | 2 | STOP, build error (a test imports an item that was private) | build error | none |
| 0146 | 16 | pass | pass | 1 / 2 |
| 0147, 0148, 0149 | 14 | pass, but the 0147 inline test is not seen | pass, the 0147 test fails on old code | 1 / 2, then 2 / 2 |
| 0150 | 56 | pass | build error | 2 / 1 |
| 0153 | 64 | pass, but the restart test (inline) is not seen | build error | 1 / 2 |
| 0154 | 94 | pass | pass | 2 / 2 |
| 0155 | 22 | pass | pass | 1 / 1 |
| 0162 | 25 | pass | pass | 1 / 1 |
| 0163 | 55 | STOP, build error (tests use the new `analyze::hop`) | build error | none |

Rule "B+, else B": 10 of 13 pass, 3 STOP. None of the 3 is a true defect:
- 0143 is a false alarm: a perf fix, its tests are ignored by design.
- 0145 is a false alarm: a nits branch that is not a fix.
- 0163 cannot be judged: the tests need the new API, so the old code cannot build them.

Limits found:
- Nine of the ten passing branches hold at least one new test that passes on the old code (guard
  or fake: the script cannot tell). A rule "every new test must fail" would stop them all. The
  rule "at least one fails" lets one fake test hide behind a good one. This is how 0163 item 3
  would pass.
- A test of a new function cannot build on the old code (6 of 13 branches with B+). The agent
  must write the test against the old API first, as in 0162.
- A branch that is not a fix (0143, 0145) needs an opt-out: a trailer `No-fail-first: <reason>`,
  read by `tools/check-trailers.py` as `Golden-change` is.

### The three named defects

| Defect | A | B |
|---|---|---|
| 0147 test pins the wrong rule (`41c3a66`) | Not caught. The test pins the wrong rule, so the mutants of that rule die. A weak signal on the alert wiring (`alert_on_verdict`). | Not caught. The test fails on the old code like a right test; B+ on `41c3a66` is "cannot judge" (the test calls `host_stalled`, a new method). B+ confirms the 0147 fix `3f7cee5`. |
| 0163 item 3 restart test cannot fail | Caught: `tick_loop` and `isp_loop` replaced by `Ok(())` survive. | Not caught. The test is inline and uses new types (`IspHop`), so B+ gives "cannot judge" and B does not see it. |
| 0155 agent did not run the rows on the old code | Not the aim of A. | B would have run them: 1 of 2 rows fails on old code, so the box is true. B automates the check; it finds no fault here. |

Count over the past fixes of 0140-0155 (11 branches): B stops 2 and both are false alarms, so it
catches 0 true defects and confirms 9 claims "fails without the fix". A was run on 4 units, not
on all 11 (2.8 hours); it flagged 1 of the 2 named defects.
Neither option catches 0147: a wrong expectation fails the old code like a right one, and a
mutant of the rule is still killed by the test. Only a rule-level oracle (task 0178) or a
review sees it.

### Recommendation

**Use option A as an advisory report that the coordinator runs on a fix branch, not as a gate.
Do not build B as a gate.** Main reason: A flagged the defect of 0163 item 3, and B caught none
of the 13 branches for a true defect while it stops 2 branches that are right.

Do this when the owner says yes:
1. Add to the brief template (`docs/process/coordinator.md`) one line: for a fix branch, run
   `cargo mutants --workspace --in-diff <diff of the fix commits>` and read each missed mutant.
   Use only the lines of the fix commits, not the whole branch, to keep noise and minutes low.
2. Task 0111 widens from "core files" to "fix lines in any crate" and stays p3 and advisory.
3. Write `cargo-mutants` into the dev image, so a run does not pay the 2-minute install.
4. Revisit a gate after 2026-12-16 (rule C12 freezes new mechanisms until then) and after a
   second sighting of the class. If it comes, build B+ with the fallback to B and the opt-out
   trailer; budget 1 day (script about 150 lines, test file, one CI line).

### Cost per branch

| | A (advisory) | B+ with fallback (gate) |
|---|---|---|
| Docker minutes | median 7-8 (25 mutants); 0140 about 35; 2 or 3 for a small fix | 0.5-2 (one old build, a few tests) |
| Extra tool | `cargo-mutants` in the image | none |
| False alarms | noise survivors (4 of 13 survivors seen); a human reads them | 2 of 13 branches stopped, 1 cannot be judged; needs the opt-out trailer |
| Catches | the missing test of the live loop (0163); weak wiring (0147 area) | claim "fails without the fix"; no true defect in 13 branches |
| Blind to | a wrong rule that a test pins (0147) | a fake test next to a good one; a test of a new API; inline tests (only in B+) |
| Build cost | about 0.5 day: one doc line and an image change | about 1 day |

### Open decisions for the owner

1. A as advisory, B as gate, or both? Recommended: A advisory now.
2. Gate or report? Recommended: report until 2026-12-16 and a second sighting.
3. Put `cargo-mutants` in the dev image? Recommended: yes, it saves 2 minutes per run.
