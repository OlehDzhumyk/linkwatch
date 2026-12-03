---
id: 0198
title: M2: a channel that is 6 % busy is reported as an anomaly
status: todo
priority: p3
size: s
depends: 
branch:
---

## Why

Live-data test of master (cd54699). Of 396 anomalies in a 5-day session, 341 are "channel busy %".
Most have a peak of 6 to 8 % against a usual 0.8 %. The detector compares with the usual value
and has no floor, so a quiet channel makes every small rise an anomaly. 6 % busy cannot hurt a
connection; the real peaks (25 %, 55 %) are lost between them (and after the cut of task 0197).

Failing input (synthetic): channel busy 0.8 % for a day, with ten 1-minute rises to 7 %. Expected:
no anomaly. A rise to 40 % for 3 minutes stays an anomaly. Today: ten anomalies for the 7 % rises.

Model: Sonnet. Kind: behaviour change; the floor is a named constant in `analyze/limits.rs` with a
reason (the busy share where Wi-Fi quality starts to fall; give the source in the doc line).

## Done when

- [ ] A floor for `channel busy` (and a check for the other metrics: signal 12 dB steps of 1 minute may be noise too; decide per metric, write the reason).
- [ ] Test rows: 7 % rises give none, 40 % gives one. Fails on the old code.
- [ ] Golden diff explained per entry.

## How to check

`TARGET_VOLUME=lw-target-0198 scripts/ci.sh --docker` passes.
