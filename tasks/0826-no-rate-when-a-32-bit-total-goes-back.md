---
id: 0826
title: "A router total of 32 bits that goes back gives no false rate"
status: todo
priority: p2
size: xs
depends: 0824
branch:
---

## Why

Report of 0824, limit 1. A total of 32 bits that goes back is read as an overflow. When the router cleared its counters, this is false: 3 GB, then 5000 bytes after 15 s gives 691 Mbit/s in the session. The defect is older than 0824 and needs no sleep.

## Done when

- [ ] A red test first: the example above gives no rate.
- [ ] A total that goes back gives a rate only when the reset mark says that it was an overflow, by the rule of `counter_reset.rs`. There is no second rule. When it is not certain, the rate is absent.
- [ ] The poll after it gives a rate again. A real overflow that is certain keeps its rate (test).
- [ ] The row about this limit in `docs/LIMITS.md` is corrected or removed. The comment of the field says it.

## How to check

The tests, each red without the change; full CI on the CI host. No golden file changes.

Files you own: `crates/lw-router/src/**`, `crates/lw-model/src/model/observer_samples.rs`, `src/web/ui/src/api/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0826-*.md`
