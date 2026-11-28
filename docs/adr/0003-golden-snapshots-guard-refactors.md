# 0003. Golden snapshots guard refactors; behaviour changes are reviewed entry by entry

* Status: accepted
* Date: 2026-11-28

## Context

Large moves were done by several agents in parallel. Unit tests did not cover the whole report.

## Decision

Each fixture in `testdata/golden/` has `expect.json` (short, for review) and `snapshot.json`
(the whole report, floats rounded). A refactor must not change either. A behaviour change may;
its author explains every changed entry, and the owner reviews it. Real-data fixtures stay local
(`local-*`, gitignored) until a person has read them.

## Consequences

* Good: moves are safe to merge; behaviour changes are visible.
* Bad / cost: fixtures must be kept small; a new output field changes every snapshot once.

## Alternatives considered

* Unit tests only: they did not catch surface disagreements (0.13 review).
