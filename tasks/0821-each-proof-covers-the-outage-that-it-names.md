---
id: 0821
title: "A path with proof names the layer of another outage only when its answers cover that outage"
status: todo
priority: p2
size: s
depends: 0819
branch:
---

## Why

Round 1 of the review of 0819 (`reviews/2026-12-23-0819-*`, f3). The check of the cover does not run when a path with proof has the most counted ticks. So the proof of one path can name the layer of another outage that it covers little or not at all. The same results were there before 0819.

- Row A: the cable fails from 53 s to 126 s, and our speed test runs from 69 s, so only 16 ticks count. The Wi-Fi fails from 73 s to 122 s with proof. Today: the line, High, for the cable. No counted tick of the cable has an answer.
- Row B: the Wi-Fi is silent from 100 s to 200 s. The cable has router answers from 52 s to 152 s, then no link. The counts are equal. Today: the line, High, with 52 % of the outage covered.

## Done when

- [ ] Rows A and B give `router_or_beyond`, live and in the report. Each row is a test, red without the change.
- [ ] Each path with proof must cover the outage of each failing path without proof before it names its layer.
- [ ] The controls of 0819 (a line outage that one path notices later) keep their layer and confidence.
- [ ] The reviewer found 14 report episodes with `internet_problem` and no counted answer of the hop (0 counted ticks, or evidence of another path). The report says whether each kind is correct.
- [ ] ADR 0027 no longer names this limit, or names what stays.

## How to check

A generated check with one to three paths, before and after. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures.

Files you own: `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `docs/adr/**`, `CHANGELOG.md`, `tasks/0821-*.md`
