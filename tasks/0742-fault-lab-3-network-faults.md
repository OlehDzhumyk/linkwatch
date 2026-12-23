---
id: 0742
title: "Fault lab 3: network faults and near faults"
status: blocked
priority: p2
size: m
depends: 0740, 0741
branch:
---

## Why

These rows give the layer accuracy and the false alarms.
Specification: [docs/design/fault-lab.md](../docs/design/fault-lab.md), sections 5.1 and 5.4. No work before the pause ends and before the owner accepts the draft.

## Done when

- [ ] Rows N1 to N10 and N4b, Q1 to Q5 run by id, with a seed. The start inside the tick, the duration, the strength and the path change with the seed.
- [ ] Test: two runs with different seeds have different start phases and durations; the same seed gives the same plan. Repeats that are copies are red here.
- [ ] Each network fault is made on the far side. Test: `tc qdisc` and `ip link` in `mon` show the same before and during a fault, except the lost link of N2 and N3.
- [ ] The witness tells N4 from N5: in N4 the provider hop is silent, in N5 it answers. If it does not, the run is invalid.
- [ ] N9 and N10 use one path. A layer in N10 becomes "claimed too much", also when the layer is the true one.
- [ ] Q2 has the silent gateway from the start of the session, not from the middle.
- [ ] The truth has the time before and after each command, from the monotonic clock.
- [ ] Each row ran one time and its witness is valid. The report of this task lists the results and changes no `accept` value. A wrong answer of linkwatch is a finding, not a reason to edit the table.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No product file changes.

## How to check

One smoke set by hand, as in 0741. The task is done when the lab is correct, not when linkwatch is right.

Files you own: `tools/fault-lab/**` without `score.py`, `tasks/0742-*.md`
