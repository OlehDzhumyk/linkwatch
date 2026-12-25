---
id: 0833
title: "The session says why a WAN rate of the router is absent"
status: done
priority: p3
size: s
depends: 0829
branch: t3/task-0833
---

## Why

Review of 0826, f4. A rate of the router is absent for about ten causes (the doc comment of `RouterSample::wan_rx_mbps`), and the session does not say which one. It is not one small closed field: each of the four rates has its own cause in the same poll (task 0829: a 0 in one counter takes only its own rate), and some causes are about this host (a sleep, a slow answer), others about the totals.

## Done when

- [x] A decision first: one cause for each rate, or one for the poll with the counters that it is about. Is it an event at the first loss, or a field in each poll? State the size for one week at a poll each 15 s.
- [x] The cause is a closed enum. Each cause in the doc comment of `wan_rx_mbps` has one value and one test. A `match` has no `_` arm.
- [x] No name and no text blames the router or the network for a cause that this host can make: a sleep, and an answer that took too long.
- [x] The bundle and the guest view follow the header of `crates/lw-store/src/evidence/redact.rs`. An older session has no cause: that means "not known".

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: `crates/lw-router/src/**`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-store/src/evidence/redact/records.rs`, `crates/lw-web/src/api/guest_view/records.rs`, `src/web/ui/src/api/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0833-*.md`

## Decision

One cause for each rate, as a field in each poll with an absent rate (`router.no_rate`), not an event: the four rates have different causes in one poll, and a reader of one line needs no other line. Size for one week at a poll each 15 s (40,320 polls, not compressed): a good router 0 bytes in each poll with four rates (its first poll has 102 bytes); a router without counters 94 bytes in each poll, 3.8 MB. With `slow_answer` in all four rates of each poll it is 4.3 MB. A poll each 5 s, the shortest pause: three times as much (11.4 MB for a router without counters).

## State table

Written before the code. "Rates": which of the four have the cause. The rows are in the order of priority: when two are true, the upper one is stored. The reason of the order: a fact about this host excuses the router, so it goes first; without two totals there is no time to judge, so an absent total goes before the time; a slow answer (this host can make it) goes before the totals; a cause of this counter goes before `total_went_back`, which another counter can make.

| Case | Cause | Rates | Test |
|---|---|---|---|
| H1: the first poll of a run | `first_poll` | all | each test |
| H1: a sleep in the request of this poll or of the poll before, also when no answer came | `host_slept` | the totals of that request | `a_time_that_...`, `a_total_that_did_not_come_...` |
| H1: a sleep between the answers that makes their time longer than 300 s | `host_slept` | all | `a_time_that_...` |
| H1: a sleep between the answers, not over 300 s | none, a rate | | `a_time_that_...` |
| H1: a clock step | none: no wall clock is in the rule (`poll_time.rs`) | | none, by construction |
| H3: another address or port (after failed polls) | `new_address` | all | `a_router_that_was_lost_...` |
| three failed polls in sequence | `failed_polls` | all | `failed_polls_have_...` |
| two failed polls | none, a rate | | `failed_polls_have_...` |
| H3: no answer to one of the four calls | `no_answer` | its own | `a_total_that_did_not_come_...` |
| H3: an error in one of the four calls, or an answer without the total | `no_total` | its own | `a_total_that_did_not_come_...` |
| H3: a router without the service of the totals | `no_total` | all, in each poll after the first one | `a_router_without_totals_...` |
| the poll after an absent total | `no_total_before` | its own | `a_total_that_did_not_come_...` |
| less than 1 s | `short_gap` | all | `a_time_that_...` |
| more than 300 s awake | `long_gap` | all | `a_time_that_...` |
| H1: an answer over a fifth of the time, now or before | `slow_answer` | the totals of that request | `a_time_that_...` |
| H2: a counter at 0 that was above 0, and the poll after it | `zero_total` | its own | `a_total_that_gives_no_rate_...` |
| H2: the first 0 of another counter, without a proof | `total_went_back` | the other three | `a_total_that_gives_no_rate_...` |
| H2: a counter that comes back from 0 with a small total, without a proof | `zero_total`; the other three `total_went_back` | all | `a_counter_that_comes_back_from_0_has_...` |
| H2: a counter that was never above 0 | none, the rate 0 | | `a_total_that_gives_no_rate_...` |
| the total stays at the 32-bit limit | `at_limit` | its own | `a_total_that_gives_no_rate_...` |
| H2: a real reset | `total_went_back` | all | `a_total_that_gives_no_rate_...` |
| H2: an overflow of 32 bits with a proof | none, a rate | | `an_overflow_that_is_not_certain_...` |
| H2: an overflow of 32 bits without a proof | `total_went_back` | all | `an_overflow_that_is_not_certain_...` |
| growth faster than the limit | `too_fast` | its own | `a_total_that_gives_no_rate_...` |
| a value of a newer version | reads as `other` | | `each_cause_has_its_stored_name_...` |
| a line of an older version | no cause: not known | | `a_line_without_a_cause_...` |
