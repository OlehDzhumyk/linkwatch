# 0001. The decision logic is a pure core; IO stays at the edges

* Status: accepted
* Date: 2026-11-28

## Context

The verdict is the product. Before 0.12 the rules were spread over the web layer, three session
loaders and a 600-line `finish()`, so the same session could give different answers in the CLI
and the web, and no rule could be tested without IO.

## Decision

`model`, `classify`, `analyze`, `verdict` and `compare` are pure: no sockets, files, clock or
tokio. Time comes in the data. Services (`session`, `run`, `check`) do IO and call the core.
Surfaces (CLI, web, support pack) only format. Crate boundaries enforce it since the workspace
split (ADR 0007): a core crate has no higher crate and no tokio in its dependencies, so an
import of them does not compile (review keeps the dependency list so), and its `clippy.toml` bans the
clock, files, the environment, threads, sockets and subprocesses (ADR 0008).

## Consequences

* Good: every rule can be tested with plain values and replayed on recorded data (`--reclassify`).
* Bad / cost: data the core needs must be passed in explicitly; no shortcut to "read it here".

## Alternatives considered

* Module rules in a document only: agents and people did not follow them (see 0.11 review).
