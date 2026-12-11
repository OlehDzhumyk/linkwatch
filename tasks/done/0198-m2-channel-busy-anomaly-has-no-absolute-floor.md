---
id: 0198
title: M2: a channel that is 6 % busy is reported as an anomaly
status: done
priority: p3
size: s
depends: 
branch: t3/w13-analyze-on-base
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

- [x] A floor for `channel busy` (and a check for the other metrics: signal 12 dB steps of 1 minute may be noise too; decide per metric, write the reason).
- [x] Test rows: 7 % rises give none, 40 % gives one. Fails on the old code.
- [x] Golden diff explained per entry.

## How to check

`TARGET_VOLUME=lw-target-0198 scripts/ci.sh --docker` passes.

## Result

A channel busy minute below 20 % is no anomaly (`BUSY_ANOMALY_FLOOR_PCT` in `analyze/limits.rs`).
The floor applies to the value, not to the rise, so the usual value does not move it: where 30 % is
usual, a rise to 40 % stays an anomaly, as before.

Source of 20 %: one vendor's voice guideline (Plasma Cloud,
<https://support.plasma-cloud.com/hc/en-us/articles/12710618586141>, "keep below 20 % for clear
audio"); other vendors' values not checked.

Decision per metric:

- `channel busy %`: floor 20 %. Below it the channel meets the voice guideline above.
- `signal dBm (weaker)`: no change. No labelled session shows which 1-minute steps are noise. The
  deviation floor of 5 dB stays. One committed fixture has a real 23 dB drop.
- `router RTT ms`, `internet RTT ms`: no change. The deviation floor of 5 ms stays.

Golden diff:

- Committed fixtures: none. They have no channel busy anomaly.
- `local-k-a` (`snapshot.json`, `snapshot-reclassified.json`, not committed): one entry removed from
  `anomalies`, `channel busy %` with a peak just below 20 % on a usual value below 1 %. The signal
  entry stays. Edited by hand; the local golden check did not run in this branch.

Mutation check (CI host): the signal got `Some(BUSY_ANOMALY_FLOOR_PCT)` in `anomalies`.
`busy_anomalies_start_at_a_floor_and_the_other_metrics_have_none` failed:

```
assertion `left == right` failed: values under 20 stay anomalies
  left: ["router RTT ms", "internet RTT ms"]
 right: ["router RTT ms", "internet RTT ms", "signal dBm (weaker)"]
```

## Follow-ups

- Run the local golden check on `local-k-a` after the merge.
- A floor for `signal dBm (weaker)` (for example only at or below `DEGRADED_SIGNAL_DBM`) needs a
  labelled session first.
