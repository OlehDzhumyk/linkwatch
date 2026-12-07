# 0011. An episode cut at its start by a monitor gap is marked, not joined

* Status: accepted
* Date: 2026-12-06

## Context

The monitor can stop inside an outage (upgrade, crash, host suspend) and start again while it
lasts. The analyzer then sees two episodes per path around the gap. In
`testdata/golden/upgrade-v0.13.0` one outage of both paths gives an 8 s and a 2 s part (task
0332). The 2 s part starts at the first tick of run 2. Its real start and its first state
(`onset_state`, which the layer verdict reads) are not known, but its finding had confidence
`high` and an empty `blinded` list. ADR 0010 already names "a run that starts inside an outage" as
a source of a state that is no proof.

## Decision

An episode that starts at the first tick of its path after a named monitor gap is marked as cut
at its start. A named gap is one that the report lists in `monitor_gaps`: a restart with `gap_s`
above `START_GAP_MIN_S`, or a host suspend (`analyze::limits::named_gap`). The finding of such an
episode gets one `blinded` entry (element `timing`, by `monitor_gap`) and at most `medium`
confidence. Its attribution and cause stay: the monitor measured the path down. An observer
finding is not changed, as in the other masking rules.

Rules that follow:

1. The episode is not joined with the episode before the gap. The count of incidents stays one
   per measured part.
2. "First tick of its path": the gap begins (its end minus its length) at or before the start of
   the episode, the episode starts within `RUN_START_SLACK_S` of the gap end, and no coverage span
   of the path (ticks with link) starts between the gap begin and the episode. A path that had a
   fine tick after the gap saw the outage begin; its episode is not cut. A short gap does not
   split the coverage (spans up to `merge_gap_s` apart are joined); then only the slack bounds
   it, and a path with fine ticks in the first `RUN_START_SLACK_S` after the gap can be marked
   too (it is a mark, not a join).
3. Only the start is marked. An episode that ends at the gap has a known start and a known first
   state; its duration is a lower bound, as for an episode at the end of a session.

## Consequences

* Good: the report names the unknown start with an existing field; no new report field.
* Good: a layer verdict from an unknown first state is never shown with high confidence.
* Bad / cost: one outage across a restart still counts as two incidents.
* Bad / cost: the step runs in stage `context` (it reads the events and the coverage), before
  the incident counts and the M10 cap; per-incident masking is otherwise in `attribution`.

## Alternatives considered

* Join the episodes of one path across the gap: the count is right, but the report then says the
  outage went on in a stretch nobody measured, which M9 forbids ("no conclusion inside the
  gap"). It also needs the join before attribution, in files outside stage `context`.
* Leave it: the start stays unnamed, and a high confidence rests on a first state that is not the
  first.
