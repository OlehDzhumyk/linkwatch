---
id: 0866
title: "The host suspects are rows with one small judge, or the idea stops"
status: todo
priority: p2
size: m
depends: 0865, 0656
branch:
---

## Why

Owner 2026-12-26 ([docs/design/analysis-concept.md](../docs/design/analysis-concept.md), step S4). A new signal that judges changes about 6 places today. As a row it is one. The gain is not proved.

## Done when

- [ ] Step 1, on paper, no code: the 10 suspects of `candidates.rs` as rows with the four kinds (act, witness, condition, symptom). If 3 or more need a column that no other row uses, stop and report.
- [ ] Step 2 only after a yes of the coordinator: the judge runs beside the code of today, in tests only. Each golden and private session gives an equal result (check K1).
- [ ] Stop point: go on only if the rows and the judge are not longer than the code that they replace, with 3 special cases or fewer. Else the code of today stays.
- [ ] The result has no probabilities. A number for a person is a count.
- [ ] If it stays: an ADR. If it stops: the reason in this file, and 0629 loses this dependency.

## How to check

Equal snapshots; the checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures.

Files you own: named in the brief
