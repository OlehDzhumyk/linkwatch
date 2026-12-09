---
id: 0454
title: 0326 round 2c review r1 fixes: no restart loop without a builder, scheduler tests, outage kind, perf ratio above the base
status: doing
priority: p1
size: s
depends: 0326
branch: t3/w50-0326-2c
---

## Why

## Done when

- [ ] 
- [ ] Owned files: 

## How to check

## Why

Review of 0326 round 2c (reviews of 0326 already have 2 rounds; this task holds round 3+). Findings: .git/handover/review-0326-2c-opus.md (f1-f9).

## Done when

- [ ] f1: with no builder or no heavy queue, `daily_loop` waits for the stop (one warn line, no `TaskRestart`); test.
- [ ] f2, f3: the regular-build and clock-step-back tests fail when their branch is deleted.
- [ ] f4: `DailyOutage` stores the incident kind (v1 is not frozen until merge).
- [ ] f5: phase B compares memory above the base. f6, f7, f8 fixed or stated.
- [ ] `src/cli/wire.rs` installs the builder (one line).

## How to check

Full CI on the CI host; local golden check; 60-day perf test in local Docker (coordinator).
