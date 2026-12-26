# 0008. Deterministic gates: clippy lists per crate, commit trailers for golden and baseline changes, hooks are a seatbelt

* Status: accepted
* Date: 2026-11-30

## Context

Agents write most of the code. Review alone did not keep the core pure (ADR 0001) or the golden
files honest (ADR 0003): a rule that a person must remember is broken sooner or later. The
cargo workspace (ADR 0007) makes a wrong import fail to compile; it was not done at the date of
this record. An architecture review of the first gates (tasks G5-G7) found ways past each of them.

## Decision

A rule that matters is a check that fails in CI, and it does not pass in silence.

1. **Clippy lists per crate keep the pure crates pure (since W11, task 0213).** The
   `clippy.toml` of `lw-model`, `lw-core` and `lw-security` bans the clock, files, the
   environment, threads, sockets and subprocesses (`disallowed-methods`, `disallowed-types`);
   `lw-live` and `lw-support-report` have their own lists. Clippy has no test exemption, so a
   test that needs a banned call has `#[expect(..., reason)]`. Upward imports and tokio need no
   list while a core crate has no such dependency: the import does not compile (ADR 0007).
   No check reads the dependency lists; review does.
   *History:* until W11, ast-grep rules and a check of their file patterns were the bridge. The
   rules, the check and their CI steps are removed; ast-grep is not used any more.
2. **Commit trailers are the gate for golden and baseline changes.** A commit that changes a
   golden fixture (expectations or recorded inputs) or the comparator `golden_tests.rs` needs
   `Golden-change: <reason>`. A commit that changes `tools/size-baseline.json` (also a smaller
   number or a new key) needs `Baseline-change: <reason>`. `ratchet-baseline.toml` keeps the
   reason of each raise in the file. `ak trailers` checks the commits of a branch (rules
   `[check.trailers.*]` in `.agent-kit.toml`, task 0327); it skips merge commits. It runs in
   `scripts/ci.sh`, in the device CI and in the Stop hook, not on GitHub.
3. **Hooks are a seatbelt, not a gate.** `.claude/hooks` stop common accidents in an agent
   session. They can be bypassed and are not trusted; CI is.
   *2026-12-06:* the owner removed the guard hooks; see [rules-map.md](../process/rules-map.md), rows H2, H4, H5.
4. **Reproducible and honest.** Proptests run with a fixed seed in CI. Master runs are never
   cancelled. Generated files are compared even without `.git`. The local run checks what GitHub
   checks (task 0144): `scripts/ci.sh --docker` runs the trailer check on the host before the
   container starts (a Docker copy of a worktree has no git data, so a missing trailer would show
   only after the push), and installs the hygiene tools into the target volume
   (`scripts/install-ci-tools.sh`, cached). `OFFLINE=1` keeps the skip: each skipped gate prints
   `skipped: <what>` and the last line is `ci: passed with N skipped gates`, never `all checks
   passed`. `ci.sh` and `ci.yml` run the same build and test steps. Only GitHub runs the static
   builds, gitleaks and the online zizmor audits. Only `ci.sh` runs the `ak` gates (GitHub has no
   `ak`, task 0327).
5. **Ratchets with baselines: a number may only shrink.** `ak ratchet` (rules in
   `.agent-kit.toml`) holds the file sizes (`file-lines`, `test-file-lines`, task 0327) and the
   `test-sleep`, `test-wall-clock` and `#[allow]` hits (task 0257). `tools/size-ratchet.py` holds
   the function sizes.
6. **`unwrap` and `expect` are deny lints; casts are not checked.** A per-file clippy ratchet
   (task G9: `tools/clippy-ratchet.py`, a baseline, a source parser for test code) guarded 4
   `unwrap` calls and about 55 lossy casts that never caused a defect. It is gone. `Cargo.toml`
   denies `clippy::unwrap_used` and `clippy::expect_used` (`clippy.toml` allows both in tests), and
   the cast lints are off by owner decision (2026-11-30). The 4 old baseline hits in `src/main.rs`
   were not code of ours: the ratchet forced the lints with `--force-warn`, which also reports in
   code that a derive macro makes (clap `Subcommand`, `value_enum` with `default_value_t`). A plain
   deny lint does not report there, so no `#[expect]` is needed.
7. **Local CI skips the feature-less test run; GitHub CI runs it.** It needs a second full debug
   build, the largest cost of a local run, and `cargo clippy --all-targets --no-default-features`
   already type-checks every target. `FULL=1 scripts/ci.sh --docker` runs it locally (task 0149).

## Consequences

* Good: a layer break, an unexplained golden change or a silent skip fails the build, with a
  message that says what to do.
* Bad / cost: a clippy list knows names, not effects: a new way to do a banned thing needs a new
  line. The ratchets and their self-tests must be kept.
* Bad / cost: a push that does not go through `scripts/ci.sh` or the device CI gets no `ak`
  gate: no trailer, ratchet, privacy, doc path or context budget check.
* Bad / cost: the first `--docker` run on a new volume needs network access and downloads the
  tools (about a minute); later runs use the cache. Lossy casts are not checked any more.

## Alternatives considered

* Wait for the workspace split: the core would stay unguarded for weeks of agent work.
* Rely on hooks: they run only in agent sessions and can be bypassed.
* Keep the clippy ratchet for casts: 500 lines of tooling for counts that never mattered.
* Grep scripts for `use crate::`: missed `super::`, globs and macros; ast-grep sees the syntax tree.
