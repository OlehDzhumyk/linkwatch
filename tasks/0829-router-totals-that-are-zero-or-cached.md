---
id: 0829
title: "Router rates: a total of 0 for one poll, a router that caches, and true texts"
status: done
priority: p2
size: s
depends: 0826
branch: t3/task-0829
---

## Why

Review of 0826 (`reviews/2026-12-24-0826-*`, f1 to f8). Some routers answer 0 when they cannot read the interface (`miniupnpd`, `upnpsoap.c`). The totals 3 GB, 0, 3.001 GB at 15 s then give 1600 Mbit/s in the session. Some texts promise more than the code can.

## Done when

- [x] f3: a red test first: 3 GB, 0, 3.001 GB. No false rate in any of the four counters, and no false reset mark. A router that really starts at 0 has a rate again after some polls (test).
- [x] f1, f6, f8: `docs/LIMITS.md`, `limits.rs` and the CHANGELOG say: the 20 % is true only when the router reads its counters during the request; a router that caches has a larger error; one overflow is enough when the total passes its old value again.
- [x] f2, f5: the texts name the two assumptions: a reset clears all totals, and a 32-bit counter starts again at 2^32.
- [x] f4: the texts name the condition: a poll period under 12 s and a total that needs more than 1.25 s. The session says the cause of an absent rate, if this is one small closed field; if not, a task for it (it is not: task 0833).
- [x] f7: a row with the sent total at its limit.

## How to check

The tests, each red without the change; full CI on the CI host. No golden file changes.

Files you own: `crates/lw-router/src/**`, `crates/lw-model/src/model/observer_samples.rs`, `src/web/ui/src/api/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0829-*.md`

## State table

Written before the code. The state is per counter: "held" is the last total above 0 with the time of its poll, "zero" says that the last answer was 0. A 0 is a proof of nothing: a failed read and a real start give the same answer. R1: a rate needs two totals above 0 (exception: a counter that was never above 0). R2: a 0 does not take the place of the held total, so the mark compares over it. R3: the first 0 can be a reset, so without a proof of another counter it takes the rates of all four. R4: a certain reset ends each held total.

| Case | Totals | Stored state | Cause | Test (`zero_totals_tests.rs`) |
|---|---|---|---|---|
| H1a | old, 0, 0, old+ | rates absent until the second total above 0; mark absent at the 0, then "no reset" | failed read | `a_failed_read_of_all_totals_...` |
| H1b | 0 (first poll), old, old+ | no rate at "old", then a rate | failed read at the start | `a_failed_read_of_all_totals_...` |
| H2a | 0 in one counter, the others go on | only this counter has no rate, in 2 polls | failed read of one total | `a_0_in_one_counter_...` |
| H2b | 0 in one counter, no other total is a proof | no rate of the four at the first 0; later zeros take only their own | reset or failed read | `a_0_without_a_proof_...` |
| H2c | 0 in all four | no rate in 2 polls, no mark at the 0 | reset or failed read | `a_failed_read_of_all_totals_...` |
| H3a | old, 0, small, small+ | mark "reset" one time at "small", a rate at "small+" | real restart | `a_real_start_at_0_...` |
| H3b | old, 0, 0, 0, small, small+ | as H3a: a rate at the second total above 0 | restart, then no traffic | `a_real_start_at_0_...` |
| H3c | old, 0, old+ | mark "no reset" only from a total that no line reaches from 0 | failed read | `a_failed_read_of_all_totals_...` |
| H4a | old, 0, sleep, old+ or small | no rate; the mark has the time since "old" | sleep of this host | `a_sleep_or_...` |
| H4b | old, 0, failed poll, old+ | no rate at old+, then a rate | failed poll | `poll_rates.rs`: `a_0_and_a_failed_poll_...` |
| H4c | old, 0, three failed polls, old+ | as H4b | the poller looks for the router again | `poll_rates.rs`: `a_0_and_a_failed_poll_...` |
| E1 | old, 0, no answer for this total, small | no rate, no mark: an absent total ends the held one (rule of 0667) | failed request | `a_sleep_or_...` |
| E2 | 0 in one counter while another total is a certain reset | mark "reset" one time, not again at the next total | real restart | `one_reset_...` |
| E3 | 0, 0, 0 and never above 0 | rate 0 as before (I3) | the router does not count, or no traffic | `a_counter_that_was_never_above_0_...` |
