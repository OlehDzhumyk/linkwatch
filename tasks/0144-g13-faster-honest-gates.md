---
id: 0144
title: G13: local CI checks what GitHub checks; the clippy ratchet becomes two deny lints (review of 893adbd..f7b6fa5)
status: todo
priority: p1
size: m
depends: 
branch: 
---

## Why

Quality and speed, from the review of 893adbd..f7b6fa5:

1. `scripts/ci.sh --docker` says `ci: all checks passed` after it skipped six gates: ast-grep,
   commit trailers, cargo-machete, typos, actionlint, zizmor. An agent worktree copy has no git
   data, so the trailer check never runs before a merge. A missing `Golden-change` trailer is
   found only after the owner pushes master, where it cannot be fixed without a history rewrite.
   The tools exist (`scripts/install-ci-tools.sh`), the run just does not use them.
2. The clippy ratchet (`tools/clippy-ratchet.py` 265 lines, its test 222 lines, a source
   skeleton parser for test code, `tools/clippy-baseline.json`, a `--rekey` step and a trailer
   branch) guards 4 `unwrap` calls and about 55 lossy casts of tick and byte counts. The casts
   have not caused a defect. `unwrap_used` and `expect_used` can be plain `deny` lints today
   (`clippy.toml` already allows them in tests). The 4 `unwrap_used` hits that the baseline
   puts in `src/main.rs` are not in its text (no `.unwrap(` there): they most likely come from
   the `#[derive(Parser)]` expansion at `src/main.rs:43`. The ratchet counts generated code.

Files: `scripts/ci.sh`, `scripts/install-ci-tools.sh`, `.github/workflows/ci.yml`, `Cargo.toml`,
`src/main.rs` (the `Parser` item only), `tools/clippy-ratchet.py`, `tools/test_clippy_ratchet.py`,
`tools/clippy-baseline.json`, `tools/check-trailers.py`, `tools/test_check_trailers.py`,
`AGENTS.md`, `docs/adr/0008-deterministic-gates.md`, `CHANGELOG.md`.

The owner decides item 2 before work starts (casts: drop the gate, or `#[expect(…, reason)]` at
each site and deny the three cast lints).

## Done when

- [ ] `scripts/ci.sh --docker` runs `tools/check-trailers.py` on the host (python3 and git are on
      the Mac) for `merge-base(master)..HEAD` before it starts the container; a violation stops
      the run.
- [ ] `scripts/ci.sh --docker` installs the missing hygiene tools into the target volume (one
      `install-ci-tools.sh` run, cached in the volume) instead of skipping them; `OFFLINE=1`
      keeps today's skip and the final line then says `passed with N skipped gates`.
- [ ] The source of the 4 `unwrap_used` hits in `src/main.rs` is named in the hand-off. When it
      is generated code, one `#[expect(clippy::unwrap_used, reason = …)]` on that item covers it.
      `[lints.clippy]` denies `unwrap_used` and `expect_used`.
- [ ] Per the owner's choice: the cast lints are denied with `#[expect(…, reason)]` at each old
      site, or they are not checked. Either way `tools/clippy-ratchet.py`, its test and
      `tools/clippy-baseline.json` are deleted, and `check-trailers.py` checks only the size
      baseline.
- [ ] CI (`ci.yml`) and `ci.sh` run the same list of steps; AGENTS.md (byte budget: net smaller)
      and ADR 0008 say what changed.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes and prints no `skipped:` line.
Make one throw-away commit that changes a golden file without a trailer: the run stops before
the container starts. Do not keep that commit.
