# 0007. A cargo workspace enforces the layers

* Status: accepted (migration in progress: W1, W2, W3, W4 done)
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
* The root crate keeps the old paths with `use lw_model as model`, `use lw_config as config`
  and `use lw_core::{analyze, classify, compare, verdict}`.

## Consequences

* Good: a wrong import does not compile; crates build and test in parallel.
* Bad / cost: a one-time move; public items need `pub` at crate boundaries.

## Alternatives considered

* A script that greps `use crate::` edges: weaker, easy to bypass.
