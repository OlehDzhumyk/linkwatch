---
id: 0272
title: G17: one command runs clippy and tests of changed crates in Docker, short output
status: done
priority: p1
size: s
depends:
branch: t3/verify-changed-crates
---

## Why

Owner, 2026-12-06 (do now; an exception to the freeze of rule 12). The fast check must show what
fails in CI for changed crates. Today `scripts/verify-fast.sh` runs no tests and skips clippy on
macOS.

## Done when

- [x] One command runs clippy (`-D warnings`) and the tests of the crates changed against the base, in Docker, also on macOS.
- [x] Output is short: result, first errors, path of the full log. Exit code is not 0 on a failure.
- [x] A change that cannot be mapped to a crate (workspace manifest, lock file, root `src/` or `tests/`) still gets checked; show each case.
- [x] It waits for the `ak heavy` slot limit.
- [x] A broken lint and a broken test each make it fail (show the output).
- [x] Time is measured (cold and warm). The task says: Stop hook, or only before the report, and why.
- [x] Owned files: scripts/verify-changed.sh, scripts/verify-changed.test.sh, docs/process/coordinator.md, AGENTS.md, CHANGELOG.md, tasks/*.md, scripts/ci.sh (one line: run the test), .github/workflows/ci.yml (one line: run the test; owner yes, 2026-12-06)

## How to check

Run the command on a branch with a deliberate fault, then on a clean branch.

## Result

`scripts/verify-changed.sh`; tests: `sh scripts/verify-changed.test.sh` (`scripts/ci.sh` and the
GitHub workflow run them).
Review round 1 (2026-12-06) found three false passes, now fixed: local commits on `master` were
not checked; only default features were compiled; dev-dependency features hid a broken build.
Clippy now runs with and without default features, each with and without `--all-targets`. Not
covered: each extension feature alone (`router-audit`, `cve`, `alerts`) and tests without default
features; full CI covers them.
Warm times on the development Mac after the fix, 2026-12-06: whole workspace with no source change
16 s; one leaf crate 9-16 s; `lw-model` (all 17 crates) 45-60 s; the first run of the new
compilations on a warm volume 53 s. The cold time was not measured again (before the fix: 101 s with
two compilations of the four; expect more). The wait for an `ak heavy` slot comes on top.
Run it before the report, not in a Stop hook: the hook limit is 120 s, a cold run is near that
limit or over it, and a slot wait has no useful bound. A Stop hook would also run after every turn.
