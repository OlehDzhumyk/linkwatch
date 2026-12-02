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
are in `src/run/tick`, outside `lw-core`). Highest level that can encode the class: a gate that
runs the new tests against the old source. This is a new mechanism, so the plan-depth rule
applies: a spec first, then the owner's yes (HANDOFF "Needs owner"). Start after 0159, so the
`Rejects:` line has run on a few branches, (owner, 2026-12-02: checks born from review may start now).
Model: Sonnet for the spec. Kind: spec, then tooling.

## Done when

- [ ] Spec in this file: two options with Docker minutes measured on one real fix commit (for
      example `d456ae7`): (a) widen the `--in-diff` scope of 0111 to the root crate; (b) a script
      that checks out the parent's non-test files, keeps the new test files, runs the changed tests,
      and requires at least one failure.
- [ ] The report says how many past fix commits (the 0140-0155 fixes) each option catches. Count
      the two defects above and name any false alarm.
- [ ] Recommendation and the cost per branch. The owner decides; no code before the yes.

## How to check

`python3 tools/tasks.py check` passes. No code change in this task.
Files you own: `tasks/0174-*.md`.

## Spec (draft, measurements pending)

Work log of the design agent, 2026-12-02. This text becomes the final spec.

- Unit of the check: a branch, from its merge base with `master` to its head. A fix branch often
  commits the failing test first and the fix next (task 0162: `d69c012`, then `d456ae7`), so one
  commit is the wrong unit.
- Measured so far: `cargo-mutants` is not installed in the dev image (`deskd-dev-check`).
- Fix branches of tasks 0140-0155 (23 merges with `src` changes) are the sample for the catch count.
