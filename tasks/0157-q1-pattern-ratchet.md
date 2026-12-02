---
id: 0157
title: Q1: pattern ratchet in CI (unwrap, sleep in tests, allow, unsafe)
status: done
priority: p1
size: m
depends: 0116
branch: t3/pattern-ratchet-ci
---

## Why

"Trust pyramid" review (agent-workflows `topics/verification-pyramid.md`, WORKFLOW §15.2): a
repeated mistake must end in a check that names the fix, not in a line of prose. Four patterns
are deterministic. Today `size-ratchet.py` holds sizes only. Model: Sonnet. Start after W4
(0116) and its Opus review. Run alone first; task 0158 may run in parallel (other files).

## What

`tools/pattern-ratchet.py` (standard library only, like `tools/size-ratchet.py`). Run by the CI
job `gates` and by `scripts/ci.sh`. Rules are data in the script: id, regex, globs, scope
(`prod` or `test`), `fix` text that names what to use instead.

| id | pattern | scope | fix names |
|---|---|---|---|
| `unwrap` | `.unwrap()` | prod | `?`, a typed error, or `expect` only in tests (deny lint covers `expect`) |
| `test-sleep` | `std::thread::sleep`, `tokio::time::sleep` | test | wait on an event, a channel or `tokio::time::pause` and `advance` |
| `allow` | `#[allow(`, `#![allow(` | all | fix the lint, or `#[expect(..., reason = "...")]` |
| `unsafe` | `unsafe` as a word | all | there is none: the crate forbids it; use a safe API |

- Test code: files under `tests/`, `*_tests.rs`, `tests.rs`, and everything after a
  `#[cfg(test)]` line to the end of the file (the repo puts test modules last; state this rule in
  the script header).
- Baseline: `tools/pattern-baseline.json`, `{ "<rule id>": { "<path>": <count> } }`. Keep it
  this simple: `ak ratchet` will read the same shape, and then the script moves to `ak` (when
  `ak` runs in linkwatch CI). `update` rewrites it with lower counts only.
- `check`: fail only when a rule adds occurrences in a file (count above baseline, or a new
  file with a count). The message names the rule, the file, `+N` and the `fix` text. Fewer is
  free.
- Raising the baseline needs the `Baseline-change: <reason>` trailer: extend
  `tools/check-trailers.py` (it knows only `tools/size-baseline.json`) and its self-test, same
  rule: a larger number or a new entry needs the trailer, a smaller number or removal does not.
- Inline exception on the offending line: `ratchet-allow(<rule id>): <reason> until YYYY-MM-DD`.
  The line is not counted until the date. An expired one fails with its file and line.
  The date comes from the command line (`--today`, default the real date), so tests are fixed.
- The first baseline is the current counts. Add no source change except a comment-free baseline.

Rule source (owner, 2026-12-02): Anti-Slop was checked; it covers TypeScript with Oxlint only,
nothing for Rust. So the rules grow from linkwatch's own findings: a class seen twice in review
(task 0158 lists them) becomes a rule here, with a `fix` message. Do not copy a rule set from
another project.

## Done when

- [x] `python3 tools/test_pattern_ratchet.py` passes: one table of cases per rule (count up fails
      with the fix text, count down passes, `#[cfg(test)]` tail and `tests/` are test scope,
      `unsafe_code` is not `unsafe`, exception valid, exception expired fails, new file fails).
- [x] Proof on a real past commit, named in the report: check out its parent, run `update`, apply
      the commit, run `check`: it fails with the right rule. One for `unwrap` and one for
      `test-sleep`. Candidates (verify each, they are hints): `4d9bb86`, `fd6a730` (sleep),
      `764e083`, `e335404` (unwrap). If none adds one, take any older commit that does.
- [x] `tools/check-trailers.py` and `tools/test_check_trailers.py` cover the new baseline file.
- [x] CI job `gates` and `scripts/ci.sh` run the self-test and `check`; `docs/process/coordinator.md`
      "Tools" has one line; CHANGELOG `Unreleased` / Internal has one entry.
- [x] `--no-default-features` and the full CI pass. No golden change.

## How to check

`TARGET_VOLUME=lw-target-0157 scripts/ci.sh --docker` passes.
Files you own: `tools/pattern-ratchet.py`, `tools/pattern-baseline.json`,
`tools/test_pattern_ratchet.py`, `tools/check-trailers.py`, `tools/test_check_trailers.py`,
`scripts/ci.sh`, `.github/workflows/ci.yml`, `docs/process/coordinator.md`, `CHANGELOG.md`.
Do not edit `AGENTS.md` (task 0158 owns it; the byte budget is tight).
