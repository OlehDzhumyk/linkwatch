---
id: 0138
title: G12: close the bypasses of the new gates (architecture review of G5-G7)
status: doing
priority: p1
size: m
depends: 0106, 0107, 0108
branch: t3/g12-close-gate-bypasses
---

## Why

An architecture review found ways past the new gates: `super::` and glob imports pass the
upward-import rule, a rule whose globs match no file passes silently, the local trailer check
and the generated-file checks skip without saying so, CI on master can cancel or skip the
trailer check, the hooks miss quoted and `sh -c` forms, and fixture inputs change without a
trailer. Kind: tooling. No Rust behaviour change, no golden change.

## Done when

- [ ] The upward-import rules catch `super::` paths that reach the crate root, glob and alias imports of the root, and paths in macro arguments; each debt entry is allowed only in its own file.
- [ ] A check fails when a core rule's `files` globs match no file, or a core file has no rule; CI and `scripts/ci.sh` run it.
- [ ] `scripts/ci.sh` prints the trailer range it used and says when it skips; generated-file checks work without `.git`.
- [ ] CI does not cancel runs on master and fails when the push range is unknown or empty.
- [ ] `guard.sh` blocks quoted and `sh -c` golden updates, `git commit -n` and `-c core.hooksPath`; AGENTS.md calls hooks a seatbelt.
- [ ] `check-trailers.py` needs `Golden-change:` for fixture inputs and golden tolerances, and treats a baseline re-key as no growth.
- [ ] The clock and fs rules catch aliased chrono imports, jiff, `Path::exists`, `read_dir`, `metadata`, `std::env`, `std::thread`, `socket2`.
- [ ] Proptests use a fixed seed in CI.
- [ ] Clippy bans `std::process::Command::new` crate-wide.
- [ ] ADR 0008 records the gates; ADR 0001 says ast-grep enforces the layers until W11.

## How to check

`TARGET_VOLUME=lw-target-g12 scripts/ci.sh --docker` passes. Each gate rejects a scratch violation (see the branch report).
