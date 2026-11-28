# 0006. Size limits with a ratchet

* Status: accepted
* Date: 2026-11-28

## Context

Agents wrote 600-line functions and 2000-line files; nothing stopped them.

## Decision

Functions at most 80 lines, files at most 500 (800 for tests). `tools/size-ratchet.py` in CI
fails on a new offender or a grown old one; old offenders are listed in
`tools/size-baseline.json` and may only shrink. `AGENTS.md` has a byte budget too.

## Consequences

* Good: regressions fail CI, not review.
* Bad / cost: a pure move must re-key the baseline (`update --rekey`).

## Alternatives considered

* `#[allow]` on each old function: touches many files and hides the debt in the code.
