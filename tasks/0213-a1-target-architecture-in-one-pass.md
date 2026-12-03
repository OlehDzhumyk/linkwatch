---
id: 0213
title: A1: move the code to the target architecture in one pass (S1 typed analyzer stages, W5-W11 crates), one Fable worker
status: done
priority: p1
size: l
depends: 
branch: t3/target-architecture-one-pass
---

## Why

Owner, 2026-12-03: finish the architecture before more bug fixes, in one pass by one Fable worker.
Reviews 3-5 found defects that came from state kept twice in the analyzer. Scope: task 0124 (S1,
with items 1-3 of 0212) and tasks 0117-0123 (W5-W11). Plan: `docs/ARCHITECTURE.md` §3.0,
ADR 0007. R1 (0125) is a separate Opus review of this branch before the merge.

The worker first collects facts (current code, dependency graph, the task files above, reviews in
`HANDOFF.md`, open bug tasks 0208, 0209, 0211, 0212), then writes its own steps and Done-when
criteria in this file, then writes code.

## Facts (worker, 2026-12-03)

- The stages of ARCHITECTURE §3.1 exist (`analyze/stages/`), but they share one `IfAcc` (about 40
  fields) and pass `Tracked = (Episode, EpFlags)` with `cause: None` and a default `Finding`.
- The root crate holds 17 modules. Upward imports to cut: store -> `config::Storage`, `live::Live`;
  `router/advice` -> `live`; run -> `web`; check -> `run`. `live` is read by store, advice, agg,
  run and web, so it needs a crate below them.
- `tools/**` is closed for this task. `tools/size-baseline.json` and `tools/pattern-baseline.json`
  have path keys and the ratchets read only `src/` and `crates/`. A file move needs a re-key.

## Decisions (reversible; the owner can change them)

1. **Files that have a baseline key stay at their paths.** A module folder becomes a crate in
   place: `src/<module>/Cargo.toml` with `[lib] path = "mod.rs"`. So no baseline key changes and
   no file in `tools/**` changes; the compiler enforces the layers (ADR 0007). A manifest in
   `crates/<name>/` with a path to `../../src/` does not work: clippy then reports
   `crates/<name>/../../src/...` and the size ratchet does not know the key. Files without a
   baseline key go to `crates/<name>/src/`. Other option: move everything to `crates/<name>/src/`
   and run `update --rekey` on both baselines; that needs an edit in `tools/**` (owner). It is a
   `git mv` step with no code change; see "Left".
2. **New crate `lw-live`** (`live`, `agg`): the live state is read by store sinks, the router
   advisor, run and web. Other option: keep `live` in `lw-run` and move `advice` out of the router.
3. **`check` and `control` are modules of `lw-run`** (services): `check` calls
   `run::resolve_ifaces`; `control` is the handle that run serves and web calls.

## Steps

S1 (lw-core, no golden change):
- S1a `Episode.cause` is a `Verdict`; `Finding` has no `Default`.
- S1b `OwnTicks`: one struct for the scan, tail, speed-test, self-traffic and overrun counters
  (`OpenEp`, `EpFlags`, `IncidentFacts`). Delete `OwnActivity::scan_or_tail`.
- S1c One `ScanTail` per path: `DnsMemory::record` and `PathClassifier::feed` take `OwnActivity`;
  the live loop and `--reclassify` compute it once per tick.
- S1d `IfAcc` becomes typed parts (link, quality, rtt, radio, own load, episodes). Each stage
  takes only the parts it reads. Stage functions: ingest, episodes, cross_path, attribute,
  iface_report. `Analyzer::report` only calls them.

Workspace (each step: cut the import, then make the crate; no golden change):
- W5 `lw-store` (store; `clock` goes to `lw-sense`). `Storage` moves to `lw-model` (as `Classify`
  did in W2); the writer tells a `Sink` what it wrote.
- W5b `lw-live` (live, agg). `Live` implements the store `Sink`.
- W6 `lw-session`.
- W7 `lw-tls`, `lw-router` (features `audit`, `cve`), `lw-notify` (feature `alerts`), `lw-site`,
  `lw-security`, `lw-speed`. `advice` imports no `wifi`.
- W8 `lw-run` (run, check, control). The binary starts the web server and gives run a handle.
- W9 `lw-web` (web, support_report).
- W10 `src/main.rs` and `src/cli/` only: arguments and wiring.
- W11 each crate has a `clippy.toml` with its banned methods and types; the ast-grep bridge
  rules, their tests and their CI steps go away.

## Done when

- [x] S1: `Episode.cause` is `Verdict`; `Finding` has no `Default`; `scan_or_tail` is deleted.
- [x] S1: one `OwnTicks` type carries the own-activity counters from `OpenEp` to `IncidentFacts`.
- [x] S1: `DnsMemory` has no `ScanTail` (it is a part of `PathClassifier`); the test
      `src/run/tick/hop.rs` (live states against `session::load` with and without `reclassify`)
      shows that the live loop and `--reclassify` agree.
- [x] S1: no struct of the analyzer state has more than 12 fields (`Ingested` 10, `IfAcc` 9,
      `ClosedEp` 11); each stage has unit tests (`ingest` got 5 new ones). `IncidentFacts` is the
      input record of the attribution, not state.
- [x] W: `cargo metadata` shows the crate graph of ARCHITECTURE §3.0; the root package has only
      the binary (`src/main.rs`, `src/cli/`).
- [x] W: no crate depends on a crate of a higher layer; `lw-run` does not depend on `lw-web`;
      `lw-store` depends on no `lw-config` and no `lw-live`.
- [x] W11: `lw-core`, `lw-model` and `lw-security` ban clock, files, environment, threads,
      sockets and subprocesses by clippy; the ast-grep rules are removed from the repository and
      from CI. Checked: `Utc::now`, `TcpStream` and `Path::exists` in `lw-core` fail clippy.
- [x] `git diff master -- testdata/golden` is empty. One `Golden-change:` trailer exists (commit
      W6): the comparator `golden_tests.rs` changed one line, the path to `testdata/golden` from
      the manifest of `lw-session`. No expectation and no comparison rule changed.
- [x] `git diff master -- tools .claude HANDOFF.md` is empty.
- [x] Docs agree with the code: ARCHITECTURE §3.0, CONTRACTS, ADR 0001, 0007, 0008, AGENTS.md, CHANGELOG.
- [x] `TARGET_VOLUME=lw-target-0213 FULL=1 scripts/ci.sh --docker` passes at e8191a0:
      `ci: all checks passed`, no skipped gate. The first run was red once (cargo-machete: an
      unused `anyhow` in `lw-check`).

## How to check

1. `TARGET_VOLUME=lw-target-0213 FULL=1 scripts/ci.sh --docker`: the last line is `ci: all checks passed`.
2. `git diff master --stat -- testdata/golden tools .claude HANDOFF.md`: no output.
3. `cargo metadata --no-deps --format-version 1`: compare the `lw-*` dependencies with "Steps".
4. Add `chrono::Utc::now()` to a file of `lw-core`: clippy fails.

Files you own: the whole repository except `.claude/**`, `tools/**` and `HANDOFF.md`.

## Review R1 fix round (2026-12-03)

- [x] 1. Docs say what the compiler enforces (imports of crates that are not dependencies), what
      clippy enforces (banned names) and what only review does (the dependency lists).
- [x] 2. `lw-live` takes tokio `sync` only and bans tokio tasks, timers, files and sockets by
      name; `std::thread::Builder` is in all five lists. Checked with a probe function.
- [x] 3. `masking`, `context` and `observer` take typed parts; only `iface_report` takes the
      whole path state, and the doc says so.
- [x] 4. `cargo build --no-default-features` at the root builds no rustls and no `lw-tls`
      (`cargo tree`: 0 lines); `default-members` is one explicit list.
- [x] Should fix: one episode sort key; the `wan_down` rule is in `masking`; no dead branch in
      `report.ts`; ADR 0008 title and item 1; `stages/context.rs` is 313 lines (tests apart).

## Physical move (owner decision, option a; 2026-12-03)

- [x] `git mv` of the in-place crates to `crates/<name>/src/`; no code change; golden files unchanged.
- [x] Both baselines re-keyed with `update --rekey` (one commit with a `Baseline-change:` trailer);
      no number is larger. This is the only change in `tools/`.
- [x] The root package is the binary (`src/main.rs`, `src/cli/`). The UI project stays in
      `src/web/ui/`: `package.json`, `scripts/check-ui.mjs` and the size ratchet read it there.
- Not done: the aliases `use lw_x as x` stay. The move does not make them unneeded (they keep
  `crate::model::..` paths, as in W1 to W4); a removal is a rename in about 300 lines.

## Left

1. `tools/check-rule-globs.py` and `tools/test_check_rule_globs.py` run in no CI step now.
   Delete them when `tools/` is open (task 0123).
2. Task 0212 items 4 and 5. Bug tasks 0208, 0209, 0211 are not touched.
3. `HANDOFF.md` is not updated (closed for this task).
4. Owner: remove the aliases `use lw_x as x` in all crates (also W1 to W4), or keep them.
   Recommended: keep until the bug tasks are merged, then one mechanical task.
