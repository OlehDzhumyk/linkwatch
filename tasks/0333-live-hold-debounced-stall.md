---
id: 0333
title: "Live verdict after a stall: the debounced path states keep the stall after the hold ends"
status: done
priority: p1
size: s
depends: 0304
branch: t3/task-0333
---

## Why

Review of 0304 (Gemini, round 1, f2; pre-existing on master). The path classifier
(`crates/lw-core/src/classify.rs`, `PathClassifier::feed`) feeds the bad states of late
(`overrun`) ticks into the debounce. After 3 or more late bad ticks (default debounce 3) the
debounced state is bad. `OverrunHold` (`crates/lw-run/src/tick/overrun.rs`) holds the verdict only
on late ticks and, since 0304, one tick after them. The next on-time ticks then show the
debounced stall as the live verdict (live status, verdict-change event) for up to `debounce_ticks`
ticks, though the host stall caused it. The alert needs `min_outage_s`, so no alert follows; the
report (analysis) is not affected.

## Done when

- [x] Decide (Opus): skip late ticks in the bad-state debounce, or hold the verdict for
      `debounce_ticks` on-time ticks after a held late run. A real outage must not stay hidden
      longer than the debounce.
- [x] A table row fails on master: 3 late bad ticks, then on-time good ticks: no live verdict
      change. Second-family review (observer rule).

## Decisions (Opus, 2026-12-07; round 2 after review 1)

- Hold the live verdict after a held late run (`OverrunHold`), not skip late ticks in the
  classifier. Reasons: (1) `PathClassifier::feed` is shared with `--reclassify`; a skip there
  changes the recorded transitions of the report path. (2) When every tick is late, the hold ends
  after `MAX_HELD_OVERRUN_TICKS` and shows the debounced states; with late ticks skipped they
  never turn bad, so a real outage stays hidden for the whole stall. (3) The rule stays in one
  place, the hold.
- Round 1 rule (debounce - 1 on-time ticks, counted across late ticks) leaked: each late bad tick
  starts the recovery count of the paths again (review 1 rows A, B, C, D).
- The rule (lead decision, round 2): every held late tick (good or bad) starts the settle window
  again. The window ends after `settle` on-time ticks in a row; then the verdict of the tick shows.
  An on-time tick whose verdict is `AllOk` shows at once and the window goes on.
- Adapted: `settle` is `2 * (debounce_ticks - 1)`, not `debounce_ticks - 1`. Proof: with debounce
  3, `LATE, LATE, DEAD, OK, OK, OK` (a stall; the bad tick on time ends the debounced run) and
  `LATE, LATE, DEAD, DEAD, DEAD` (a real outage) give the same verdicts of the ticks
  (`all_ok, all_ok, router_problem, router_problem, router_problem`) up to the fifth tick. A window
  of `debounce_ticks - 1` must show one of them on the fifth tick, so it leaks the stall (row D) or
  hides the outage the same way. A bad run that holds late ticks ends after at most
  `debounce_ticks - 1` bad on-time ticks, and the recovery needs `debounce_ticks` good ticks: so
  `2 * (debounce_ticks - 1)` on-time ticks cover every stall, and no shorter window does.
- Bound: a real outage on time shows on the `2 * debounce_ticks - 1`-th on-time tick in a row after
  the last late tick (5 for debounce 3; 1 for the light profile). An outage on time without a late
  tick still shows on the `debounce_ticks`-th tick.
- Cap: adapted to `MAX_HELD_OVERRUN_TICKS + 2 * (debounce_ticks - 1)` held ticks in one window (not
  `+ debounce_ticks`): a clean stall of `MAX_HELD_OVERRUN_TICKS` late ticks and a full window must
  not reach it, or a real outage after the stall gets the stall mark. At the cap the verdict
  shows with the stall mark (`host_stalled`, not urgent), as at the end of the hold. Late and
  on-time ticks in turn (row B) end there.
- The stall mark clears after `max(STALL_CLEAR_ON_TIME_TICKS, 2 * debounce_ticks - 1)` on-time ticks
  in a row: the debounced states can keep the stall that long. No change for debounce up to 3.
- A late good tick starts the window too (Opus f3): the late ticks before it can have started a
  bad run that a bad on-time tick completes (row D). A recovery is not held, so this costs no
  delay of a recovery.

## Decisions of the follow-up (task 0339, Opus, 2026-12-07)

- No flap rule in `PathClassifier` (review 2 f2). After a stall, on-time flapping (`STALL x3`,
  then `OK, OK, DEAD` again and again) keeps the debounced state bad, as on master, and the hold
  shows it after the settle window, without the stall mark. Reasons: (1) every third tick on time
  loses all probes: that is network evidence, not the stall. (2) The stall decides on which side
  of the debounce hysteresis the flapping starts (review 0339 r1 f2). With no stall, the same
  flapping stays `all_ok` (the paths never get `d` bad ticks in a row). After `STALL x d` it shows
  `router_problem` without the stall mark and, after `min_outage_s`, an urgent outage alert. An
  outage on time before the same flapping (`DEAD x d`) gives the same verdicts and alerts, and
  the hold cannot tell the two apart. The trade-off: a stall can turn flapping that showed
  nothing into an urgent network alert; we accept it, as the full loss on every `d`-th tick on
  time is a real network fault. (3) A flap rule in `PathClassifier` changes the recorded transitions and `--reclassify`
  (golden files) for every flapping path, not only after a stall. Row:
  `on_time_flapping_after_a_stall_shows_as_after_an_outage_on_time`.
- The cap and a real outage on time (review 2 f3), kept. When late ticks and bad ticks on time
  come in turn (`STALL, DEAD` again and again), the outage shows at the cap with the stall mark
  (row `an_outage_shows_when_late_and_bad_ticks_come_in_turn`). So the alert names the host and is
  not urgent; the urgent alert comes only after `clear_after` ticks on time in a row, then
  `min_outage_s`. Reasons: when every second tick is late the host is stalled, and a tick on time
  right after a late tick can still fail from the stall (the rule of task 0304). The other option,
  "count only held ticks whose layer differs", was not taken: a stalled host shows the same layer
  as a dead router, so an equal layer is no proof of an outage on time. The report is not
  affected: the analyzer reads the ticks, not the live verdict.
- A broken stall reaches the cap (review 2 f4), kept. A tick on time that shows `AllOk` does not
  start the count of held ticks again. So with debounce 3, `STALL, OK, STALL x5` holds 6 ticks
  before the ticks on time, not 5, and the cap (9) comes one tick earlier than after a clean
  stall: `STALL, OK, STALL x5, DEAD x4` shows the outage on the 4th tick on time with the stall
  mark (not on the 5th without it), and `STALL, OK, STALL x5, DEAD x2, OK x3` shows the stall
  verdict for one tick (the 4th on time) with the stall mark. The mark names the host: no urgent
  alert and no network blame. The count stays simple: it limits the held ticks of one window,
  whatever ticks come between. Row: `a_broken_stall_reaches_the_cap_one_tick_earlier`.
- The tight proof pair (review 2 f5, f6; it replaces the example of round 2 as the proof that
  `2 * (debounce_ticks - 1)` is minimal). Let `d` be `debounce_ticks`. The stall
  `STALL x d, DEAD x (d - 1), OK x d` and the outage `STALL x d, DEAD x (2d - 1)` give the same
  verdicts of the ticks on time up to the `(2d - 2)`-th: the paths are bad after the late ticks,
  `d - 1` bad ticks keep them bad, and the recovery needs `d` good ticks. The `(2d - 1)`-th tick
  on time is `all_ok` for the stall and bad for the outage. So a window of `2d - 3` ticks must
  show the bad verdict of the `(2d - 2)`-th tick for both and leaks the stall; a window of
  `2d - 2` ticks tells them apart. The outage bound (`2d - 1`) is tight too. The pair needs one
  late tick or more, not `d`: the row uses `STALL x min(d, MAX_HELD_OVERRUN_TICKS)` (review 0339
  r1 f1), so every profile, `Detailed` (d = 6) too. With fewer than `d` late ticks the paths turn
  bad on a tick on time, and the last bad verdict on time is still the `(2d - 2)`-th. Row:
  `the_longest_stall_on_time_ends_inside_the_settle_window`. Only the flapping row keeps
  `d <= MAX_HELD_OVERRUN_TICKS`: it needs paths made bad by the late ticks alone, and with
  `d > MAX_HELD_OVERRUN_TICKS` the `d`-th late tick is past the hold (shown with the stall mark).
- Late ticks with partial loss (review 2 f7): they cross `degraded_loss_pct`. The loss window of
  `PathClassifier` counts every tick whose instant state is `ok`, late or not. Two late ticks with
  one internet target lost, in the default window of 30 ticks, give 2 / 30 x 0.5 = 3.3 % > 2 %:
  the path state is `degraded` until the first late tick leaves the window: 29 ticks, 1 late and
  28 on time. Kept in this task, a known limit: (1) a `degraded` path is not bad, so the live
  verdict stays `all_ok`, without an alert (row
  `late_ticks_with_partial_loss_do_not_change_the_live_verdict`; its precondition: the same ticks
  on time make the path `degraded`). (2) The analyzer skips the late tick itself (`own_load` in
  `analyze::ingest`), but it counts the 28 ticks on time recorded `degraded` after it.
  `DEGRADED_MIN_S` (60 s) is not a run (review 0339 r1 Gemini f4): the share rule adds up all
  `degraded` time (`total_s`, with a share of at least 5 %). So one stall does not make a finding,
  but three such stalls minutes apart can. The fix (late ticks not `counted` in the loss window)
  changes recorded states and `--reclassify`: task 0340 (done; fixed for `Sample::overrun` ticks; the tick after a long run: task 0357).
- Known defects on master, found in review 0339 r1 (Gemini), not fixed in this task (no
  behaviour change):
  - f1: `DnsMemory::record` takes `own` without `s.overrun`, so late DNS ticks make healthy ticks
    on time `dns_down`: a live `dns` verdict without the stall mark and a network episode. Task 0340 (done).
  - f2: `OverrunHold` counts held ticks also on an outage on time that already shows: sparse late
    ticks reach the cap and give it the stall mark (no urgent alert). Task 0343.
  - f3: `PathClassifier::debounce` starts the count again on a switch between `ok` and `degraded`,
    so after a stall good ticks on time with such switches stay bad past the settle window. Task 0343
    (the debounce rule is done in task 0340).

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI.
