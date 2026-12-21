---
id: 0591
title: Platform seam: CI compiles the whole workspace for macOS and Windows
status: todo
priority: p2
size: xs
depends: 0585, 0590
branch:
---

## Why

After 0590 every crate compiles for both targets. CI must keep it so. Design: section 6 of `docs/design/platform-seam.md`. This task closes 0404. Kind: refactor, no golden change.

## Done when

- [ ] `scripts/check-portable.sh` checks the whole workspace, not a list, also with `--no-default-features`.
- [ ] `deny.toml` has the two new targets, and `cargo deny check` passes. A new licence or advisory is a question for the owner.
- [ ] CI is green for both targets; the time per target is in the report. If it is over 5 minutes, the patch adds a cache or a longer limit.
- [ ] ARCHITECTURE section 3.4 says what the check covers and what it does not (no test run, no link).
- [ ] Owned files: `scripts/check-portable.sh`, `deny.toml`, `docs/ARCHITECTURE.md`

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: an `ignore` or a licence in `deny.toml` that the owner did not approve.

Model: Sonnet. Owner-only file: **yes**, only if the job needs a cache or a longer limit; else no.
