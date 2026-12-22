---
id: 0622
title: "compare: short holes count as up, and the text for no overlap is wrong"
status: done
priority: p2
size: m
depends: 0613
branch: t3/task-0622
---

## Why

Review 0613 r1, f3 and f5:
- `SessionResult::gaps` holds only holes above 15 s (or 5 ticks when that is longer), restarts above 5 s and suspends. A shorter hole, a tick with no result, and a cable without a link beside an active second path count as up in `compare` (`crates/lw-core/src/compare/stayed_up.rs`). The analyzer counts this time per path (`Coverage`), but it keeps no times.
- The web UI says "No incidents overlap in time." (`cmp.no_corr`) when point A failed and point B was unclear at that time. The outages did overlap; the comparison only cannot judge them.
- Review 0613 r2 f4: the detail "only a failed while 1 other observer(s) stayed online" (`kind.rs`) does not name a third point that was unclear for a part. That point is active, but the text does not count it.
- "The cable stayed up" has a second rule in the support pack: `cable_stayed_up` in `crates/lw-core/src/pack_rules/wifi_only.rs`.
- Review 0613 r3 f1: point A (Wi-Fi only) has a one-path `line_problem`. The Wi-Fi of B fails at the same time for another cause, and the cable of B is up. There is no row, so `reconcile` (`one_path.rs`) does not correct A to `wifi_problem`, although the cable proved the line.
- Review 0613 r3 f2: `own_beside` (`stayed_up.rs`) accepts any overlap. A cable with an own outage of 2 s and then no link for 18 s counts as up for 18 s.
- Review 0613 r3 f3: one tick without a link in a failed episode of 10 minutes refuses the other path for all of it, so a later or earlier outage of two other points becomes `shared_outage`.
- Review 0613 r3 f4, f5: filter the episodes by time before `was_up_beside`; the comment of `add_path` in the tests must name `CROSS_PATH_OVERLAP_SHARE`.

## Done when

- [x] A single path that is itself proven up for 90 % of an episode is a witness for `reconcile`, also without a `local_only` row (r3 f1).
- [x] The sequences of r3 f2 and f3 have rows and give the correct kind.
- [x] `analyze` gives the spans of each path without a result or a link, bounded in memory, and `stayed_up.rs` takes them out of the proven time.
- [x] No golden file of a session changes, or each change is explained.
- [x] The text for a comparison without a row is true when a point failed and the other one was unclear, in `locale_en.ts` and `locale_uk.ts`.
- [x] The detail of a `local_only` row is true when a third point was up only for a part.
- [x] The support pack and `compare` use one rule for "stayed up", or the task says why they must differ.
- [x] The row in `docs/LIMITS.md` and the text in `docs/INCIDENT-ATTRIBUTION.md` agree with the new rule.

## How to check

Rows in `compare/cluster_tests.rs`: a hole of 10 s and an unplugged cable beside active Wi-Fi, each at the time of an outage of 10 s of another point.

Rejects: the cable of B was out for all of the outage of A, and the result is still `local_only`.

## State table

`a` (and `c`, when two failed) has a network outage; `b` is the other point. "Not measured": no link, no
probe result, or no sample. Kinds are the rows of `compare`; "-" is no row.

| Sequence | Before | Now | Reason |
|---|---|---|---|
| hole of 10 s of `b`, `a` failed for these 10 s | `local_only` | - | `b` measured nothing at that time |
| the same, `a` and `c` failed | `partial_overlap`, `b` up | `shared_outage` | no path of `b` proves the line |
| 10 ticks of `b` without a result, `a` failed | `local_only` | - | no result is no proof |
| cable of `b` without a link beside active Wi-Fi, `a` failed | `local_only` | - | one path of `b` is not proven; a full witness needs all measured paths |
| the same, `a` and `c` failed | `partial_overlap`, `b` up | `partial_overlap`, `b` only active | the Wi-Fi of `b` proves the router and the line |
| Wi-Fi of `b` unclear, its cable with an own outage of 2 s, then no link for 18 s; `a` and `c` failed for these 20 s | `partial_overlap` | `shared_outage` | no path of `b` was up (r3 f2) |
| Wi-Fi of `b` unclear for 10 minutes, its cable one tick without a link; `a` and `c` failed for these 10 minutes | `shared_outage` | `partial_overlap` | the cable was up for all but 1 s (r3 f3) |
| one-path `line_problem` of `a`; the Wi-Fi of `b` failed too, its cable up for 90 % | `line_problem` stays | `wifi_problem` | the cable proves the line, also without a row (r3 f1) |
| the clock of `b` was ahead for its first 5 s, then a step back to before its first tick; `a` and `c` failed later | `partial_overlap`, `b` up | `partial_overlap`, `b` up | the ticks after the step are measured (review 0622 r1 f1) |
| one-path `line_problem` of `a` for 100 s; the cable of `b` with a network-caused outage of 8 s in it | `line_problem` stays | `line_problem` stays | the comparison counts the cable as failed: `shared_outage` (review 0622 r1 f2) |
| `b` with a tick each 5 s and none in the outage of 3 s of `a` | `local_only` | - | `b` sent no probe in the outage (review 0622 r1 f3) |
| the same, `a` and `c` failed | `partial_overlap`, `b` up | `shared_outage` | the same |
| `a` failed, `b` up, `c` without any proof | `local_only`, "only a failed" | `local_only`, "a failed ... ; 1 other observer(s) with no proof for that time" | `c` can have failed too (review 0622 r1 f5) |
| `a` failed, `b` up, `c` up only for a part | `local_only`, "only a failed" | `local_only`, "a failed ... ; 1 other observer(s) proven up only for a part of that time" | `c` can have failed too (r2 f4) |
| a cable of `b` that never had a link, its Wi-Fi up, `a` failed | `local_only` | `local_only` | a path that was never measured does not count |
