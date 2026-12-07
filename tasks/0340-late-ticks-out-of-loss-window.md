---
id: 0340
title: "Late ticks (host stall) do not feed the loss window or DNS memory of PathClassifier"
status: done
priority: p1
size: s
depends: 0339
branch: t3/task-0340-core
---

## Why

Review of 0339 (Opus r1 f4; worker item 4). Two late ticks with partial loss in one 30-tick
window cross `degraded_loss_pct` (2/30 x 0.5 = 3.3 % > 2 %). The path then stays `degraded` for
about 29 on-time ticks. The analyzer counts those on-time ticks; several stalls closer than one
window give a degraded finding of at least `DEGRADED_MIN_S` against the network for a host fault.
Gemini r1 f1 of 0339: `DnsMemory::record` (classify/dns.rs:27) gets `own` without `s.overrun`, so
two stalled DNS ticks make healthy on-time ticks `DnsDown`: live `Verdict::Dns` without
`host_stalled`, an urgent `outage:dns` alert on Light, a network `DnsDown` episode offline.
This breaks the observer rule. It exists on master; 0339 had no behaviour change in scope.
Not in scope: skipping overrun in `debounce()` (it would hide an outage when every tick is late).

## Done when

- [x] `PathClassifier::feed` (crates/lw-core/src/classify.rs) does not count an overrun tick in
      the loss window (proposal: `counted = base == Ok && !own && !s.overrun`); live loop, full
      load and `--reclassify` agree (A4 agreement test stays green).
- [x] `DnsMemory::record` does not count an overrun tick as a DNS failure (`d.ok || (!own && !s.overrun)`);
      check `OutageEvidence` treats overrun like own (`own || s.overrun`). A row each, failing on
      the old code.
- [x] Own traffic (ANALYSIS-MAP D5): the classifier skips own-traffic ticks in the loss window as
      the analyzer does for Degraded runs (`analyze/ingest.rs`), or this file records why not; a row
      if it changes.
- [x] A row: the 0339 item 4 input gives no `degraded` state on the late case and `degraded` with
      the same partial ticks on time; it fails on the old code.
- [x] Golden diff: none expected; each entry explained if any (golden-diff-explainer).
- [x] 0333 Decisions: the "its own task" line names 0340.
- [x] f3 of task 0343 (debounce: a recovery counts `ok` and `degraded` together) is done here: the
      rule is in `PathClassifier`; its decision stays in task 0343.

## Decisions (Opus, 2026-12-07)

- Own traffic stays in the loss window of `PathClassifier` (ANALYSIS-MAP D5). Reasons: (1) the
  rule needs the own-traffic limits (`self_traffic_bps`, `self_traffic_pps`) and the tick length;
  they are analyzer options, not `Classify` keys, and a new key is out of this task. (2) A
  `degraded` path is not bad: the live verdict stays `all_ok` and no alert follows. No row: no
  behaviour change. Corrected in round 2 (review r1 Gemini f6): the report CAN blame the network.
  The analyzer skips for the Degraded finding only the heavy tick and the ticks up to the merge
  gap (5 s) after it (`record_self_traffic`, `own_load` in `analyze::ingest`). A burst stays in
  the live loss window for `window_ticks` (30 s), so the `degraded` ticks recorded after the
  merge gap count as network Degraded time; bursts about 40 s apart give a network Degraded
  finding. Known defect, not in scope of this task: task 0358.
- Split after round 2: this branch has the classifier and analyzer part only (lw-core). The
  `OverrunHold` part (task 0343 f2) did not pass review and goes back to task 0343.
- Late ticks (round 2): they do not enter the loss window at all (an entry that does not count
  would push a counted tick out and shrink the evidence, review r1 Gemini f7; the window-shrink
  row in `stall_tests` guards that round-1 variant and passes on base); they do not count
  as a DNS failure; they are no gateway evidence; offline they do not name the state of an
  episode (`states_not_own`, review r1 Opus f2, Gemini f3). Live and offline read the same flag,
  `Sample::overrun` (`BadTick::sample_overrun`), so they agree.
- The tick after a long probe run (`after_long_run`, review r1 Gemini f4): not done. The live hold
  and the analyzer treat it as late, but `PathClassifier` reads only `Sample::overrun`. To see that
  tick it needs the tick length (`OVERRUN_PERIODS * tick_s` after a late tick, the rule of
  `analyze::ingest::tick_timing`). `Classify` does not hold it: `Classify::resolve(probe_ms)` only
  turns seconds into ticks and does not keep `probe_ms`. Holding it needs a new field of
  `Classify` (`lw-model`, a file outside this task) and the replay (`--reclassify`) must pass the
  same value. The sample does not flag the tick either, and a new stored field is out of this task.
  Task 0357. Until then one tick per long run still feeds the loss window, the DNS
  memory and the evidence; the analyzer's Degraded finding and the live hold skip it.

## How to check

Second-family review (observer rule): the lead starts it after this branch.

`TARGET_VOLUME=lw-target-0340 sh scripts/verify-changed.sh`, then full CI; the new rows fail on the old code (Rejects), except the window-shrink row: it fails only on the round-1 variant (late ticks pushed as uncounted) and passes on base.

## Follow-ups

- Tick after a long run in the classifier -> 0357.
- Own traffic bursts leave a path degraded -> 0358.
