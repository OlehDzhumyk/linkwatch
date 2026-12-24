---
id: 0657
title: "Whole scenarios as tests: the exact sentences that a person reads"
status: todo
priority: p3
size: m
depends: 0636
branch:
---

## Why

The golden files compare numbers and codes. Nobody checks that the few sentences at the top are true, short and do not contradict each other.
[docs/design/feature-interaction.md](../docs/design/feature-interaction.md) has 16 scenarios with the exact text.

## Done when

- [ ] One generator makes a session from a short table (ticks, survey, station, events, host samples). Only documentation addresses and invented names.
- [ ] Each scenario folder has `expect.json`, `snapshot.json` and `person.txt`: the headline, the findings and the lines of the incidents, in English and Ukrainian. The test compares exact text.
- [ ] First set: S4, S5, S6, S13 with the texts of today. S13 has a maximum number of lines.
- [ ] Each later task adds its own scenario: 0655 S1, S2, S7, S14; 0656 S15 and the new line of S4; 0659 S3; 0645 S10; 0227 S11; 0630 S9; 0635 and 0644 S16. No red or ignored test on master.
- [ ] Scenarios with two devices (S8, S9) use two sessions and the result of `compare`.
- [ ] `testdata/golden/README.md` says how to add a scenario. The agreement table stays as it is.

## How to check

The tests; the checks of AGENTS.md "Verifying". A changed sentence must make one test red.
