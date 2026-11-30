# 0008. Deterministic gates: ast-grep until the workspace split, commit trailers for golden and baseline changes, hooks are a seatbelt

* Status: accepted
* Date: 2026-11-30

## Context

Agents write most of the code. Review alone did not keep the core pure (ADR 0001) or the golden
files honest (ADR 0003): a rule that a person must remember is broken sooner or later. The
cargo workspace (ADR 0007) makes a wrong import fail to compile, but it is not done yet. An
architecture review of the first gates (tasks G5-G7) found ways past each of them.

## Decision

A rule that matters is a check that fails in CI, and it does not pass in silence.

1. **ast-grep is the bridge until W11.** `rules/` bans the clock, files, env, threads, tokio,
   sockets, subprocesses and upward imports in the core. An upward import is any path from the
   crate root (`crate::`, or a `super::` chain that reaches it) that goes on into anything but
   the core; globs and aliases of the root are banned. Known debt is one rule per path, only in
   its own files. `tools/check-rule-globs.py` fails when a rule matches no file or a core file
   misses a rule, so a move cannot switch the rules off. W11 replaces all of this with crate
   boundaries and per-crate clippy `disallowed-methods`.
2. **Commit trailers are the gate for golden and baseline changes.** A commit that changes a
   golden fixture (expectations or recorded inputs) or the comparator `golden_tests.rs` needs
   `Golden-change: <reason>`; one that grows `tools/size-baseline.json` needs
   `Baseline-change: <reason>` (a re-key after a move is not growth). CI checks every commit of a
   pull request and of a push to master; an unknown or empty push range fails.
3. **Hooks are a seatbelt, not a gate.** `.claude/hooks` stop common accidents in an agent
   session. They can be bypassed and are not trusted; CI is.
4. **Reproducible and honest.** Proptests run with a fixed seed in CI. A local check that cannot
   run says `skipped: <what> (<why>)`; generated files are compared even without `.git`.
   Master runs are never cancelled.

## Consequences

* Good: a layer break, an unexplained golden change or a silent skip fails the build, with a
  message that says what to do.
* Bad / cost: ast-grep rules work on syntax, not names: an inline non-test `mod` adds a level
  they do not see. Tests and helpers for the rules must be kept; they go away with W11.
* Bad / cost: a forced push to master fails the trailer check unless the merge-base range is
  non-empty; check that range by hand.

## Alternatives considered

* Wait for the workspace split: the core would stay unguarded for weeks of agent work.
* Rely on hooks: they run only in agent sessions and can be bypassed.
* Grep scripts for `use crate::`: missed `super::`, globs and macros; ast-grep sees the syntax tree.
