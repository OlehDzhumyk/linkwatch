---
id: 0452
title: 0451 review r2 fixes: onset day of a mark, who calls network_caused, host alert span, not_summarized writer, lease address rule
status: done
priority: p1
size: s
depends: 0451
branch: t3/w46-0451
---

## Why

Opus review r2 of 0451 (branch t3/w46-0451, head f890f344): 0 must, 5 should, 3 nit. ak allows no
third review round on 0451, so the findings live here. Review text: .git/handover/review-0451-r2-opus.md.

## Done when

- [x] f1: a mark matches the report part of the onset's UTC day, and the "shares a path" match has its path input.
- [x] f2: the doc names the caller of `network_caused` (lw-store cannot call lw-core).
- [x] f3: "host alert open at `at`" has a defined input (or the rule changes).
- [x] f4: `not_summarized` has a writer.
- [x] f5: lease public addresses have a row in the D5 redaction table.
- [x] Nits fixed or closed with a reason.

## How to check

Opus review on task 0452 (round 1); `ak check fast`.

## Round 4

Review 0452 r1: f1 the `report` trigger skips an open incident; the catch-up re-runs the match
day of a `not_made` entry while its day files exist; reader texts and hard cases match (ADR 0018
D2 rules 2, 4, 5). f3 lease row names `DhcpLeaseEvent.prev_server`. f2 done on master by the
coordinator.
