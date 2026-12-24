---
id: 0660
title: "Measurer quality 1: one list says what is good, in doubt or not read"
status: todo
priority: p3
size: m
depends: 0639
branch:
---

## Why

The report takes a doubtful value of this computer as a good one. Step S1 of [docs/design/measurer-quality.md](../docs/design/measurer-quality.md), section 7: the list (5.1), Q1, Q6, Q7 text, Q9, the five places of 3.2, the part "This device". The owner accepted the five decisions of task 0639 on 2026-12-22.

## Done when

- [ ] A signal of -1 dBm gives "in doubt", not "strong". A beacon counter that nobody read gives "not read", not 0.
- [ ] "Usual here: ..." is in the table "This device", not in the text of a healthy report (feature-interaction.md, section 8).
- [ ] Each golden snapshot gets one new part and no other change; each entry is explained.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

The rows above, each red without the change; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
