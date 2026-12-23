---
id: 0743
title: "Fault lab 4: host faults and two causes at one time"
status: blocked
priority: p2
size: m
depends: 0742
branch:
---

## Why

The first rule of the project is: the network is never blamed falsely. No test with a real process checks it today.
Specification: [docs/design/fault-lab.md](../docs/design/fault-lab.md), sections 5.2 and 5.3. No work before the pause ends and before the owner accepts the draft.

## Done when

- [ ] Rows H1, H2, H4, H5 and M1 to M6 run by id, with a seed.
- [ ] In a host row, the witness proves that the network was healthy during the whole fault. If not, the run is invalid. A harness that slows the whole machine, not only linkwatch, is red here.
- [ ] H3 changes the wall clock only with the variable of the disposable job. Test: without the variable, and in a container, it refuses and `date` is not called.
- [ ] H3: the truth and the match stay correct after the step (monotonic clock).
- [ ] H4: the time between stop and start is a gap in the session. The scorer does not count it as healthy time.
- [ ] H5: the measured traffic is above 10 Mbit/s and the witness sees lost packets. Else the run is invalid.
- [ ] M4 has two faults with different paths and different `accept` sets. Test: the answer of the cable does not decide the result of the Wi-Fi path.
- [ ] M5 is a limit row: the report shows it apart, not in the sums.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No product file changes.

## How to check

One smoke set by hand, as in 0741. H3 runs only in the job of 0744; until then it is "not run", not "passed".

Files you own: `tools/fault-lab/**` without `score.py`, `tasks/0743-*.md`
