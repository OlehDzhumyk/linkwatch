# 0007. A cargo workspace enforces the layers

* Status: accepted (migration in progress)
* Date: 2026-11-28

## Context

ADR 0001 needs a guarantee, not a convention. In one crate any module can import any other.

## Decision

Split into crates whose dependencies follow the layers: `lw-model` (types), `lw-core` (classify,
analyze, verdict, compare; no tokio, no IO), `lw-store`, `lw-sense` (probes, netlink, sysfs),
`lw-session`, `lw-run`, `lw-web`, extension crates, and the `linkwatch` binary that wires them.
`lw-core` bans `Utc::now` and `std::fs` with clippy `disallowed-methods`.

## Consequences

* Good: a wrong import does not compile; crates build and test in parallel.
* Bad / cost: a one-time move; public items need `pub` at crate boundaries.

## Alternatives considered

* A script that greps `use crate::` edges: weaker, easy to bypass.
