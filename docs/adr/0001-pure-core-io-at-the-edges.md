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
Surfaces (CLI, web, support pack) only format. Today one crate holds everything, so ast-grep
rules in CI enforce the rule (`rules/`, ADR 0008). After the workspace split (ADR 0007, task
W11) crate boundaries enforce it, so that a wrong import does not compile.

## Consequences

* Good: every rule can be tested with plain values and replayed on recorded data (`--reclassify`).
* Bad / cost: data the core needs must be passed in explicitly; no shortcut to "read it here".

## Alternatives considered

* Module rules in a document only: agents and people did not follow them (see 0.11 review).
