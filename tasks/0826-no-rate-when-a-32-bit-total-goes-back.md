---
id: 0826
title: "Router rates: no false rate after a total that goes back or a slow poll"
status: done
priority: p2
size: s
depends: 0824
branch: t3/task-0826
---

## Why

Report of 0824, limit 1. A total of 32 bits that goes back is read as an overflow. When the router cleared its counters, this is false: 3 GB, then 5000 bytes after 15 s gives 691 Mbit/s in the session. The defect is older than 0824 and needs no sleep.

## Done when

- [x] A red test first: the example above gives no rate.
- [x] A total that goes back gives a rate only when the reset mark says that it was an overflow, by the rule of `counter_reset.rs`. There is no second rule. When it is not certain, the rate is absent.
- [x] The poll after it gives a rate again. A real overflow that is certain keeps its rate (test).
- [x] The row about this limit in `docs/LIMITS.md` is corrected or removed. The comment of the field says it.
- [x] Review 0824, f6: a slow poll makes the next rate too high, up to 3.3 times in a model, because the time goes from poll end to poll end. Take the time of each total when its answer comes. Red test: a constant true rate, one poll of 14 s, then a fast one.
- [x] Review 0824, f1 to f4 (tests): a sleep of 5 s in a poll; the start time is read before the requests (the fake router moves the fake clock); `Now::read(..).real` is between two reads of `boot_ns`; four different counter values, so that a swap is red.
- [x] Review 0824, f9: the comment of the rate names each cause of "absent"; the thresholds are in a `limits` module.

## How to check

The tests, each red without the change; full CI on the CI host. No golden file changes.

Files you own: `crates/lw-router/src/**`, `crates/lw-model/src/model/observer_samples.rs`, `src/web/ui/src/api/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0826-*.md`
