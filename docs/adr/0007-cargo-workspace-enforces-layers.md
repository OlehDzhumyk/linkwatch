# 0007. A cargo workspace enforces the layers

* Status: accepted (W1 to W11 done, task 0213)
* Date: 2026-11-28

## Context

ADR 0001 needs a guarantee, not a convention. In one crate any module can import any other.

## Decision

Split into crates whose dependencies follow the layers: `lw-model` (types), `lw-core` (classify,
analyze, verdict, compare; no tokio, no IO), `lw-store`, `lw-sense` (probes, netlink, sysfs),
`lw-session`, `lw-run`, `lw-web`, extension crates, and the `linkwatch` binary that wires them.
`lw-core` bans `Utc::now` and `std::fs` with clippy `disallowed-methods`.

## Progress

* W1: `crates/lw-model` (shared types, `Msg` and `msg!`, `freq_to_channel`, `subnet_cidr`). ts-rs
  behind its `ts` feature; the root enables it for tests. A per-crate `clippy.toml` bans the
  clock, files, the environment and subprocesses.
* W2: `crates/lw-config`. `Classify` and its defaults moved to lw-model; `HttpUrl` and the
  readiness risk codes moved into config, so config imports no `classify`, `router` or `check`.
* W3: `crates/lw-core` (classify, analyze, verdict, compare). It depends only on lw-model.
* W4: `crates/lw-sense` (probe, link, wifi, host, lan). It depends only on lw-model.
  `compare` takes `SessionResult` values (a plain type in `analyze`), so it imports no service.
  The ast-grep upward-import rules went away: no core file is left in the root crate.
* W5: `lw-store`. `Storage` moved to lw-model; the writer tells a `Sink` what it wrote, so it
  imports no config crate and no live state. `clock` moved to lw-sense. New crate `lw-live`
  (`live`, `agg`): the store sink, the router advisor, `run` and the web all read it.
* W6: `lw-session`. W7: `lw-tls`, `lw-notify`, `lw-security`, `lw-site`, `lw-speed`, `lw-router`.
* W8: `lw-run` (with `control`) and `lw-check`. `run` imports no web: the binary gives it a
  `StartFrontend`. W9: `lw-support-report` and `lw-web`. W10: the binary is `main.rs` and `src/cli/`.
* W11: each `clippy.toml` holds the banned methods and types of its crate; the ast-grep bridge
  rules are gone.
* A crate root keeps the old module paths with aliases (`use lw_model as model`).
* The crates W5 to W9 were first made in place (`src/<module>/Cargo.toml`), because the size and
  pattern baselines have file paths as keys. They moved to `crates/<name>/src/` in one step with
  a re-key of both baselines (`update --rekey`) and no code change. The UI project stays in
  `src/web/ui/`; `lw-web` embeds it.

## Consequences

* Good: an import of a crate that is not in the `[dependencies]` of a crate does not compile;
  crates build and test in parallel.
* Good: a test (`tests/layers.rs`, task 0215) reads the dependency lists. It fails on a higher
  crate, on tokio in a pure crate and on a crate that is in no layer (ARCHITECTURE section 3.0).
* Limit: only review stops a new edge that keeps the layer order, or tokio that comes through a
  crate from outside the workspace.
* Bad / cost: a one-time move; public items need `pub` at crate boundaries.

## Alternatives considered

* A script that greps `use crate::` edges: weaker, easy to bypass.
