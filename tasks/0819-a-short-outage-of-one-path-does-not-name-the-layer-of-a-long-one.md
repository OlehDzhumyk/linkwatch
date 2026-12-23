---
id: 0819
title: "A path with a short outage does not name the layer of a much longer outage of another path"
status: done
priority: p2
size: s
depends: 0816
branch: t3/task-0819
---

## Why

Round 1 of the review of 0816 (`reviews/2026-12-23-0816-*`), a case that was there before 0816. One counted tick is sufficient beside another failing path (ADR 0027, decisions 2 and 4). So a path that fails for some seconds, with a router answer in each of them, names the layer for an outage of minutes on the other path. In that long outage the router was possibly silent.

## Done when

- [x] A state table first: a short path with proof beside a long path without it, for short parts of 1 %, 20 %, 50 % and 100 % of the long outage, at its start, in its middle and at its end.
- [x] The long outage gets a layer only from ticks that cover it. The limit is a named constant with its reason.
- [x] The usual line outage, in which one path notices the fault some seconds later, keeps its layer and its confidence.
- [x] A path that has the proof alone, but no result of the ISP hop, does not give `internet_problem`: only a real answer of the hop counts (the counter `hop_answered` of 0816). Found by the worker of 0816 by reading the code.
- [x] Router answers in turn, 10 s without internet, then 190 s without the line, and the Wi-Fi has no hop result in the 190 s: `line_problem`, not `internet_problem` (0816, round 2, f4).
- [x] A row for two routers with two paths each: one router hangs, the internet behind the other one fails, equal lengths. The table says which result is right.
- [x] The sentence `upstream_part` says "the ISP hop was not seen". It is not exact when the hop answered for the first time in the last seconds of the outage. The new sentence is true for both cases, EN and UK.
- [x] ADR 0027, decision 1, "One answer: the internet": in a report the hop must also be known in at least half of the ticks that name the episode (0816, round 3, f1).
- [x] Live and offline give the same answer, or ADR 0027 names the difference.

## How to check

Each row is a test with the exact headline, red without the change. Full CI, then `scripts/verify-changed.sh` with the local fixtures.

Files you own: `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `crates/lw-run/src/tick/**`, `docs/adr/**`, `CHANGELOG.md`, `tasks/0819-*.md`

## Follow-ups

- The headline `upstream` ("the ISP hop was not seen") has the same small error as `upstream_part` had. Its test is in `src/cli/reports/tests.rs`, which this task does not own.
