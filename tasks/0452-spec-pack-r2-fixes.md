---
id: 0452
title: 0451 review r2 fixes: onset day of a mark, who calls network_caused, host alert span, not_summarized writer, lease address rule
status: todo
priority: p1
size: s
depends: 0451
branch: t3/w46-0451
---

## Why

Opus review r2 of 0451 (branch t3/w46-0451, head f890f344): 0 must, 5 should, 3 nit. ak allows no
third review round on 0451, so the findings live here. Review text: .git/handover/review-0451-r2-opus.md.

## Done when

- [ ] f1: a mark matches the report part of the onset's UTC day, and the "shares a path" match has its path input.
- [ ] f2: the doc names the caller of `network_caused` (lw-store cannot call lw-core).
- [ ] f3: "host alert open at `at`" has a defined input (or the rule changes).
- [ ] f4: `not_summarized` has a writer.
- [ ] f5: lease public addresses have a row in the D5 redaction table.
- [ ] Nits fixed or closed with a reason.

## How to check

Opus review on task 0452 (round 1); `ak check fast`.
