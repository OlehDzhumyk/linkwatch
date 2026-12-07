---
id: 0332
title: "An outage across a short restart: one incident, or the part after it is marked as cut"
status: done
priority: p2
size: s
depends: 0308
branch: t3/restart-gap-outage-across-restart
---

## Why

Review of 0308 (Opus, round 2, f10). `testdata/golden/upgrade-v0.13.0`: one outage of both paths
(10:05:00-10:05:20) has a restart of 10 s inside it. The report has two episodes per path (8 s and
2 s), so `network_incidents` is 3 and `incidents.upstream_problem` is 2 for one real outage. The
2 s part starts at the first tick of run 2, so its real start is unknown, but it has `blinded: []`
and confidence high. The network is not blamed falsely (both parts were measured as down), but the
count is too high and the start is not named as unknown.

## Done when

- [x] Decide (Opus, ADR if it changes the verdict rules): join the episodes of one path across a
      named monitor gap, or mark the episode that starts at a run start as cut at its start.
- [x] A table row fails on master; `upgrade-v0.13.0` expect.json changes as decided; Golden-change
      trailer with each diff entry explained. Second-family review (verdict logic).

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI.

## Decision (Opus, 2026-12-06)

Mark, do not join: ADR `docs/adr/0011-an-episode-cut-by-a-monitor-gap-is-marked-not-joined.md`.

- An episode that starts at the first tick of its path after a named monitor gap (a restart with
  `gap_s` above `START_GAP_MIN_S`, or a host suspend) gets one `blinded` entry (element
  `timing`, by `monitor_gap`) and at most `medium` confidence. Attribution and cause stay.
- Why not join: the joined episode would say that the outage went on inside the gap, and M9 says
  nothing can be concluded there. A join must also come before attribution (stage `facts`,
  `engine.rs`), outside the files of this task.
- Uses existing fields only (`Finding::blinded`, `Element::Timing`, `BlindCause::MonitorGap`,
  `Finding::confidence`). The blind needs one new message code; see Result.
- The count stays 3 network incidents in `upgrade-v0.13.0`: one per measured part.

## Result

- `stages/context.rs` (`annotate`, `gap_before`, `mark_cut_at_start`); rows:
  `an_episode_at_the_first_tick_after_a_monitor_gap_is_cut_at_its_start` (the restart and the
  suspend rows fail on cd92bcd).
- Golden `upgrade-v0.13.0`: the two 2 s episodes (eth0, wlo1, 10:05:18-10:05:20) get `blinded`
  `timing` and confidence `medium` (was `high`, `[]`). Counts, causes and the headline do not
  change. The local fixture `local-k-b` gets the blind on one episode (confidence already low).
- New message code `b_monitor_gap_start` (args `secs`). It needs the keys
  `m.b_monitor_gap_start` in `src/web/ui/src/locale_en.ts` and `locale_uk.ts`
  (`scripts/check-ui.mjs`); those files belong to task 0305 in this wave, so this branch does not
  add them. Text: en "The monitor did not run for {secs} s before this outage: its real start and
  its first state are not known."; uk "Монітор не працював {secs} с перед цим збоєм: справжній
  початок і перший стан збою невідомі."
- Not changed (files outside this task): `docs/INCIDENT-ATTRIBUTION.md` section 10 (a per-episode
  row for ADR 0011), and the doc comments "(session level)" of `Element::Timing` and
  `BlindCause::MonitorGap` in `attribution.rs`.
