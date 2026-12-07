---
id: 0343
title: "OverrunHold: sparse late ticks never hide an on-time outage that already shows"
status: done
priority: p1
size: s
depends: 0339
branch: t3/task-0343-on-base
---

## Why

Gemini r1 of 0339 (f2 must, f3 should). Both exist on master; 0339 had no behaviour change in scope.
- f2: `OverrunHold` (crates/lw-run/src/tick/overrun.rs:138-167) counts `held_in_row` also when the
  outage already shows on time. On Standard (d = 3, settle = 4, cap = 9) two single late ticks 5 s
  apart inside a long on-time outage reach the cap: the outage turns `host_stalled` (no urgent
  alert) and `outage_since` resets (overrun.rs:190-192). A periodic [STALL, DEAD x 4] keeps it
  `host_stalled` for ever: the host hides a real network outage.
- f3: `PathClassifier::debounce` (crates/lw-core/src/classify.rs:200-203) resets `candidate` on an
  Ok <-> Degraded switch. After STALL x 3, healthy on-time ticks with a Degraded pair stay bad past
  `settle`: RouterProblem without `host_stalled`. It contradicts the overrun.rs:23 doc.

## Done when

- [x] A late tick inside an outage that already shows on time does not move it to `host_stalled`
      and does not reset `outage_since`; rows for the two-sparse-ticks case and the periodic case,
      each failing on the old code.
- [x] f3: decide (Opus) whether debounce treats Ok and Degraded as one good class for the candidate;
      a row either way; the overrun.rs doc says what is true.
- [x] Live loop, full load and `--reclassify` agree (A4 test stays green); golden diff none or explained.
- [x] Second-family review (observer rule): Opus + gemini-4-neon r1-r3; r3 Opus approve, neon f1 fixed in 5948232 (checked by the coordinator).

## Decisions (Opus, 2026-12-07)

- f3: yes, `PathClassifier::debounce` counts `ok` and `degraded` ticks together as one recovery
  when the debounced state is bad; the transition goes to the state of the last tick. Reasons:
  (1) a switch between two good states is no evidence of the outage, so it must not keep the path
  bad; (2) after a host stall it kept the stall past the settle window of the live hold, without
  the stall mark; (3) the analyzer reads the recorded tick states, not the debounced ones, so the
  report is not affected. Not changed: a switch between two bad states still starts the count again
  (`mixed_failures_do_not_reset_wrongly`), and a switch between `ok` and `degraded` while the
  path is good still needs `debounce_ticks` equal ticks. Row:
  `a_recovery_counts_ok_and_degraded_ticks_together`. Done in branch `t3/task-0340-core` (task
  0340).

## Open (0340 r2)

The f2 work of branch `t3/task-0340-on-base` (head 2756886: evidence on time from instant path
states, a refund of the cap count, the alert wait `OverrunHold::unconfirmed`, no mark on
`all_ok`) did not pass review round 2 and is not merged. Reviews:
`reviews/2026-12-07-0340-claude-opus-5-5-r2.md`, `reviews/2026-12-07-0340-gemini-4-neon-r2.md`.

- Opus r2 f1 (must): a late tick while `AllOk` shows opens a window; a real outage
  (`[LATE_OK]` then `[DEAD x 4, STALL]` repeating, d = 3) shows only at the cap with the stall
  mark and never clears. The row passes only by tick alignment. Also on master.
- Opus r2 f2 (should): the unit helper `tick()` sets `instant_fails` from the debounced verdict;
  no unit row has a good instant tick with a bad debounced verdict.
- Opus r2 f3 (nit): a second small `Vec` of instant paths per tick; a buffer could be reused.
- Gemini r2 f1 (must): healthy late ticks while `AllOk` shows fill `held_in_row`; a later real
  outage reaches the cap and stays `host_stalled`, no urgent alert. Also on master.
- Gemini r2 f2 (must): two late ticks in a row (overrun, then the tick after a long run) overwrite
  `refund` with false; `held_in_row` grows by 2 per cycle and a real outage that shows reaches the
  cap (`[LONG, AFTER_LONG, DEAD x 4] x 12`).
- Gemini r2 f3 (must, regression): the instant paths keep our own scan and speed test ticks; a
  failure of our own scan counts as evidence on time during a host stall and gives an urgent
  router alert (master reached the cap).
- Gemini r2 f4 (should): `on_time_tick` returns on a confirmed tick before the cap check and never
  clears the evidence; a blip of one tick near the end of a stall fires an urgent alert.

Design step first: a written state table of OverrunHold with every reviewer sequence as a row, then code.

## State table (design, Opus, 2026-12-07)

Values for the rows: d = 3 (`debounce_ticks`), settle = 4, cap = 9, `MAX_HELD_OVERRUN_TICKS` = 5,
clear_after = 5, `min_outage_s` = 10 (the `stall_tests::live` harness) unless a row says otherwise.

### States

The fields of `OverrunHold`. Two are new (marked *new*); the others keep their master meaning.

- `late_in_row`, `on_time_in_row`: late ticks and ticks on time in a row.
- `settling`: a window is open (a late tick was held while no outage was confirmed).
- `held_in_row`: the held ticks of the window, for the cap.
- `evidence_run` (*new*): E ticks (below) in a row since the last late tick or G tick.
- `confirmed` (*new*): the failing verdict that shows was confirmed on time: `d` E ticks in a row.
- `stalled` (the stall mark), `cleared_at` (when the mark last cleared; `outage_since`).
- `d` (*new* parameter): the debounce, for `evidence_run`.

### Inputs per tick

- `late`: `overrun || after_long_run` (as master).
- `of_tick`: the `LiveVerdict` over the debounced path states. `held`: the verdict shown before.
- `class` of a tick on time, from the paths that take part in the verdict (`note_link`):
  - **E** (evidence): a path without own activity in this tick (`OwnActivity::any` false) has a
    bad instant state (`classify::is_bad`).
  - **N** (own): not E, and a path with own activity (scan, scan tail, speed test) has a bad
    instant state.
  - **G** (good): neither. A good instant state with a bad `of_tick` is G (the debounced stall).
- A verdict is *failing* when it is not `AllOk` and not `Unknown`.

Tick symbols (the rows start after the harness's `OK x10`; index 0 is the first tick listed):
`OK`; `DEAD` (on time, both paths dead); `STALL` (late, both dead); `LATE_OK` (late, both up);
`LONG` (late: probes ran long, both dead); `AFTER` (the tick after `LONG`: `after_long_run`, both
dead); `UP_DEAD` (on time, gateways answer, internet dead on both: `UpstreamProblem`); `SCAN` (on
time, `wlo1` scans and is dead, `eth0` up: class N). RP = `RouterProblem`, UP = `UpstreamProblem`.

### Rows

"Alerts" lists key and tick index; `u` = urgent, `hs` = `:host_stalled` (not urgent), `rec` =
recovery. "Old" is master (head 7989bd4), traced by hand. "Late share" is the share of late ticks
among the bad ticks: the offline analysis reads it (`OVERRUN_STRONG_SHARE` 0.5, `OBSERVER_RATIO`
0.8); the offline class of each row is not checked here.

| id | source | input | shown verdict, mark | alerts | old | late share |
|---|---|---|---|---|---|---|
| R1 | Opus r1 f1, hard 1a | `DEAD x3, [STALL, OK, OK] x10` | RP from 2; mark from 15, stays | hs @15 | RP from 2, mark from 12; hs @12 (passes; guards the 0340 r1 code: urgent) | 0.77 |
| R2 | Gemini r1 f1, hard 1b | `OK x10, DEAD x3, [OK, STALL] x15` | RP from 12; mark from 23, stays | hs @23 | **u @22** (fails) | 0.83 |
| R3 | Opus r2 f1, hard 2a | `LATE_OK, [DEAD x4, STALL] x10`; the same with `x8` | AllOk 0-2; RP from 3; no mark | u @13 (both lengths) | RP and mark from 11, stays; hs @21 (fails) | 0.2 |
| R4 | Gemini r2 f1 (r1 f5), hard 2b | `[LATE_OK, OK x3] x12, [DEAD x4, STALL] x8` | AllOk 0-49, no mark on any tick (none at 36, the cap); RP from 50; no mark | u @60 | mark from 36 while AllOk; RP and mark from 57; hs @67 (fails) | 0.2 |
| R5 | Gemini r2 f2, hard 3a | `[LONG, AFTER, DEAD x4] x12` | AllOk 0-3; RP from 4; no mark | u @14 | RP and mark from 9, stays; hs @19 (fails) | 0.33 |
| R6 | Gemini r1 f2, hard 3b (layer) | `DEAD x6, [STALL, UP_DEAD x4] x6` | RP 2-8; UP from 9; no mark | u `outage:upstream_problem` @19 | RP to 14; UP and mark from 15; hs @25 (fails) | 0.17 |
| R6b | Gemini r1 f2, hard 3b (one_path), unit | R11 at hold level; `of_tick` on time flips between `{RP, one_path false}` and `{RP, one_path true}` | `of_tick` on each tick on time, `held` on late ticks; no mark | u @12 | mark from 14 | 0.18 |
| R7 | Gemini r2 f3, hard 4a | `[STALL x3, SCAN] x10` | AllOk 0-5; RP and mark from 6, stays (coordinator 2026-12-07: was 0-8 / 9; the scan tick does not end the late run) | hs @16 (was @19); no u | the same (passes; guards the 0340 r2 code: u) | own and late only |
| R8 | Gemini r2 f4, hard 4b (blip in an open window) | `DEAD x3, STALL, OK, OK, STALL, OK, OK, STALL, OK, DEAD, OK x10` | RP 2-13; AllOk from 14; no mark | none | mark @12; hs @12, rec @14 (0340 r2: u) | 0.43 |
| R9 | Gemini r2 f4, hard 4b (blip in a marked stall) | `[STALL x3, OK, OK] x6, STALL x3, DEAD, OK x10` | AllOk 0-8; RP and mark 9-35; AllOk from 36; mark clears @37 | hs @19, rec @36 | the same (passes) | 0.95 |
| R10 | Why f2 (two sparse ticks) | `DEAD x5, STALL, DEAD x4, STALL, DEAD x20` | RP from 2; no mark; `outage_since` = tick 2 on every tick | u @12 | mark @14, clears @15, `outage_since` moves to 15 (fails; u @12 only by alignment) | 0.06 |
| R11 | Why f2 (periodic) | `DEAD x5, [STALL, DEAD x4] x10` | RP from 2; no mark | u @12 | mark from 14, never clears (fails) | 0.18 |
| R12 | a mark from a long stall, then a periodic outage | `STALL x6, [DEAD x4, STALL] x10` | AllOk 0-4; RP from 5; mark 5-10, clears @11 (`outage_since` 11) | u @21 | mark from 5, never clears; hs @15, no u (fails) | 0.35 |
| R13 | long stall in a confirmed outage (Q1) | `DEAD x5, STALL x8, DEAD x20` | RP from 2; mark 10-16 (the 6th late tick in a row), clears @17 | hs @12, u @27 | the same | 0.24 |
| R14 | Invariant 2, `min_outage_s` 5 | `DEAD x3, STALL x5, OK x6` | RP 2-9; AllOk from 10; no mark | none | **u @7** (fails) | 0.63 |
| R15 | Opus r2 f2, unit | `held` AllOk; `(late, of_tick RP) x3`, then `(on time, G, of_tick RP) x4` | AllOk on all 7 ticks; no mark | none | a helper that takes E from `of_tick` shows RP on tick 5 (fails) | n/a |
| R16 | control: the tight pair (0333) | `STALL x3, DEAD x2, OK x6` | AllOk on every tick; no mark | none | the same | 0.6 |
| R17 | changed row (D1) | `STALL x k, DEAD x12`, k = 1..5 | first RP at `k + d - 1`; no mark | none | first RP at `k + 2d - 2` | <= 0.29 |
| R18 | changed row (D1) | `STALL, OK, STALL x5, DEAD x4` | RP @9; no mark | none | RP @10 with the mark | 0.6 |
| R19 | 0343 r1 Opus f1 | `WIFI_DEAD x5, [STALL x3, WIFI_DEAD x6] x10` | WifiProblem from 2; no RP; no mark | u `outage:wifi_problem` @12 | RP on 8-9 (0343 r1 code) | |
| R20 | 0343 r1 neon f2 (owner 2026-12-07: reopened in r2) | `WIFI_DEAD x3, STALL x3, [WIFI_DEAD x2, STALL] x10` | WifiProblem 2-11; WifiProblem and mark from 12, stays; no RP, no change to RP | hs `outage:wifi_problem:host_stalled` @12; no u | u `outage:router_problem` @16 | |
| R21 | 0343 r1 neon f1 | R14 with `eth0` `no_ip` on every tick, `min_outage_s` 5 | | no u | u `outage:single_path` @18 (0343 r1 code) | |
| R22 | 0343 r1 neon f3 (coordinator 2026-12-07) | `DEAD x3, STALL x5, SCAN, STALL x5, DEAD` | RP from 2; mark from 9 | hs @12; no u | u @14 (0343 r1 code); master: mark @12 | |
| R24 | 0343 r1 neon f4, rule 9 (coordinator 2026-12-07) | `STALL x3, DEAD x2, SPEEDTEST_DEAD, DEAD, OK x4` | AllOk on every tick | none | RP 6-8 (0343 r1 code) | |
| R25 | 0343 r1 neon f1 edge (coordinator 2026-12-07) | two wired paths, both `no_ip` on every tick | RP from 2; no mark | u @12 | none (0343 r1 code); master: u @12 (traced) | |
| R20b | 0343 r2 neon f3 (owner 2026-12-07) | `WIFI_DEAD x3, STALL x3, [WIFI_DEAD x2, STALL] x2, WIFI_DEAD x20` | WifiProblem from 2; mark 12-16 | hs wifi @12, u `outage:wifi_problem` @27 | RP from 13 (0343 r2 code) | |
| R26 | 0343 r2 Opus f1 = neon f1 | `WIFI_DEAD x3, SCAN x6, WIFI_DEAD x10`; `DEAD x3, SPEEDTEST_DEAD x9, DEAD x6` | the layer from 2; no mark | u @12 (both) | mark and hs @12, u @27 (0343 r2 code) | |
| R27 | 0343 r2 neon f2 | `ETH_DEAD x3, SPEEDTEST_WIFI_DEAD x10` | WiredProblem 2-4; AllOk from 5 | none | WiredProblem to 12, hs @12 (0343 r2 code) | |
| R28 | 0343 r2 neon f4 | `STALL x3` then `SCAN_LINK_DOWN x20` (`wlo1` loses carrier under our scan), `eth0` `no_ip` | SinglePath and mark from 9 | hs @19; no u | u `outage:single_path` @15 (0343 r2 code) | |
| R29 | 0343 r3 neon f1 | `WIFI_DEAD x3, STALL x3, [WIFI_DEAD x2, STALL] x2, WIFI_DEAD, LATE_OK x100` | WifiProblem from 2; mark from 12; AllOk (marked) from 18 | hs wifi @12, `outage:recovery` @18 | WifiProblem to the end, no recovery (0343 r3 code) | |
| R23 | 0343 r1 neon f3 second part (coordinator 2026-12-07) | `DEAD x3, [STALL x5, DEAD] x10` | RP from 2; mark from 12 | hs @12; no u | u @14 (0343 r1 code); master: the same as the row | |

### Rules

On a late tick:

1. `late_in_row += 1`; `evidence_run = 0`; `on_time_in_row = 0` unless `confirmed`.
2. If `late_in_row > MAX_HELD_OVERRUN_TICKS`: show at the end (rule 16); `on_time_in_row = 0`.
3. Else if `confirmed`: return `held`. No window opens; the tick does not count for the cap of
   the window. It counts for the weak cap (rule 23).
4. Else if `held_in_row >= cap`: show at the end.
5. Else: `settling = true`; `held_in_row += 1`; return `held`.

On a tick on time:

6. `late_in_row = 0`.
7. E: `evidence_run += 1`; `on_time_in_row += 1`.
8. G: `evidence_run = 0`; `confirmed = false`; `on_time_in_row += 1`.
9. N: `evidence_run = 0` (coordinator 2026-12-07: as `PathClassifier::feed` clears the
   candidate; row R24); `on_time_in_row = 0` unless `confirmed`; `confirmed` stays (D4).
10. If `stalled` and `on_time_in_row >= clear_after`: the mark clears (`cleared_at = at`).
11. If E, `evidence_run >= d` and `of_tick` is failing: `confirmed = true`.
12. If `confirmed`, or not `settling`, or `on_time_in_row > settle`: show `of_tick` (rule 15).
13. Else if `of_tick` is `AllOk`: return it; the window goes on.
14. Else if `held_in_row >= cap`: show at the end. Else `held_in_row += 1`; return `held`.

Show:

15. Show `v`: `settling = false`; `held_in_row = 0`. If `v` is not failing, `confirmed = false`.
16. Show at the end: the mark is set only when `v` is failing; `confirmed = false`; then rule 15.

The alert (`OutageAlert::decide` gets the gate from the hold):

17. While `stalled`, the outage alert names the host (as master).
18. Else the urgent outage alert can go only on a tick on time of class E with `settling` false.
    On every other tick no outage alert goes. The recovery message has no gate.

Rules for the code step:

19. Compute the class in the loop of `Paths::record`; no second `Vec` per tick (Opus r2 f3).
    `PathClassifier` gives the own activity of its last tick (the one `ScanTail`; no second rule).
20. Each unit row gives the class as an input; never derive it from `of_tick` (Opus r2 f2, R15).
21. The hold writes no recorded field, and the analyzer reads no `VerdictChange` event (no match
    in `lw-core` or `lw-session`). So full load, `LiveSession` and `--reclassify` read the same
    input as before: A4 stays green by construction, and no golden diff is expected.
22. Existing rows that keep their result: unit rows with class G for held on-time ticks
    (`the_tick_after_a_long_tick_counts_as_late`, `the_stall_mark_needs_every_tick_on_time...`)
    and class E for on-time failures (`an_outage_alerts_as_a_host_stall...`); `stall_tests` rows
    R16, flapping after a stall, `[STALL, DEAD]` in turn, late and good ticks in turn, the tick past
    the hold. Changed: R17, R18 (D1).

Rules added by review r1 (coordinator 2026-12-07):

23. Weak cap (R23): while `confirmed`, `weak_in_row` counts late ticks and ticks on time with
    `evidence_run < d` since the last run of `d` evidence ticks. When it is `>= cap` on such a
    tick: show `held` at the end (with the mark), `on_time_in_row = 0`.
24. While `confirmed` and `evidence_run < d`, a tick on time shows `of_tick` only when its
    verdict is the held verdict; else it returns `held` (r1 Opus f1).
25. A path that is not comparable (`PathState::is_comparable`) is no evidence (r1 neon f1),
    except when every path lacks link (more than one path): the verdict names the router, and
    every path counts (coordinator 2026-12-07, row R25; master sent the urgent alert there).
26. An N tick does not reset `late_in_row` (r1 neon f3, D3).
27. The weak cap counts only after a late tick came since the last run of `d` evidence ticks;
    without one, N ticks hold a confirmed outage with no cap (r2 Opus f1, D4; row R26).
28. Pin (owner 2026-12-07, R20): the weak cap, and the window cap when `held` is failing, show
    `held` with the mark and keep it (late ticks too) until `d` evidence ticks confirm a layer,
    `of_tick` is `AllOk` or the mark clears. The window cap with a good `held` shows `of_tick`
    with the mark (as before). A late tick with an `AllOk` `of_tick` ends the pin, and then the
    rules of a late tick without a pin apply (r3 neon f1, coordinator 2026-12-07; row R29).
29. A confirmed outage shows an `AllOk` verdict of a tick on time at once, of any class (r2
    neon f2; row R27).
30. When every path lacks link (`classify::lost_link_on_every_path`, the one rule with
    `verdict_of`), a bad path under our own activity makes the tick N, never E (r2 neon f4;
    row R28).

Rules added by follow-ups (task 0362 and 0363; rows in `stall_tests::table`):

31. (Task 0363, row R31.) In a settle window whose held verdict is failing, while no stall mark
    is set, an E tick whose verdict is the held layer counts as window evidence (G and late ticks
    between do not reset it). Enough window evidence confirms the outage again (as rule 11).
31b. (Review 0364 r1 neon f1, rows R32, R33; r2 F1, rows R34-R36.) Window evidence counts only
    before the window cap (the cap of rule 14 comes first), and confirms only when it is at least
    `d` and more than the late ticks of the window. Where half or more of the ticks of the window
    are late, the bad tick after each stall is the tail of the stall, not a flapping outage.
32. (Task 0362, rows R30, R6.) The outage time of the alert starts at the first tick of the run of
    failing verdicts, across layer changes (then the later of that start and `cleared_at`).

Rows of the follow-ups: R30 `[DEAD x4, UP_DEAD x4] x5`: u RP @12. R31 `DEAD x5, [STALL, DEAD, OK,
DEAD, OK] x10`: RP from 2, no mark, u @16. R32 `DEAD x3, OK, STALL x5, [DEAD, STALL] x2, DEAD`:
hs @13, no u. R33 `DEAD x3, OK, [STALL x2, DEAD] x5`: hs @13, no u. R34 `DEAD x3, OK,
[STALL, DEAD] x5`: hs @13. R35 `DEAD x4, OK, [STALL, DEAD, OK] x4`: hs @14. R36 `DEAD x3,
[STALL x5, OK, STALL, DEAD, STALL, DEAD, STALL, DEAD] x2`: hs @18, mark from 18. R34-R36: no u.
R6 changed: u @19 -> @12.
Open (review 0364 r1 Opus f2, now task 0371): `DEAD x5, OK, [STALL, WIFI_DEAD x2] xN`: late ticks keep `eth0`
debounced bad, and window evidence confirms a stall-made RP (u RP @13; the truth is Wi-Fi). The
same class exists in Confirmed mode (rule 24 shows `of_tick` of the held layer). A fix needs a new
tick fact (a path bad only in its debounced state); not in task 0363.

### Decisions (this design; the coordinator confirms)

- D1: an outage with `d` E ticks in a row shows on its `d`-th tick on time, as without late ticks
  (0333: a bad run kept by late ticks ends after at most `d - 1` bad ticks on time). The bound
  `2d - 1` stays for a bad verdict without such evidence. R3 needs it: 4 ticks on time between
  late ticks are fewer than `2d - 1` = 5.
- D2: rule 18. "No urgent alert from late or own ticks" is then true by construction (R14, R8).
- D3: an own failure (N) is no evidence and no tick on time for the settle and clear counts: an own
  bad tick also resets the recovery count of the classifier (`PathClassifier::feed`).
- D4: under `confirmed`, late and N ticks hold the verdict and do not break the count of ticks on
  time, so a mark clears inside a periodic outage (R12). A long stall still ends it (rule 2).

### Open questions

- Q1 (R13): a stall of more than `MAX_HELD_OVERRUN_TICKS` late ticks in a row inside a confirmed
  outage gets the mark, and the outage time starts again when it clears (master rule). The outage
  does not show on time during the stall. Recommended: keep it (the stall time is no evidence).
- Q2: `OutageAlert` measures from the start of the current verdict; an outage whose layer changes
  every few seconds can stay under `min_outage_s` and send no alert. Not caused by the hold.
  Recommended: a follow-up task, not 0343.

### Owner decision (2026-12-07)

D1-D4 approved. Q1: as master (a long stall inside a confirmed outage gets the mark; the outage time starts again). Q2: a follow-up task, not 0343.

## How to check

`TARGET_VOLUME=lw-target-0343 sh scripts/verify-changed.sh`, then full CI; the new rows fail on the old code (Rejects).

## Done (code step, 2026-12-07)

- Rows: `stall_tests::table` R1-R14, R16; unit rows R6b, R15 in `overrun_tests.rs`; R17
  (`an_outage_on_time_after_a_stall_shows_after_the_settle_window`: first RP at `k + 2d - 2` ->
  `k + d - 1`) and R18 (`a_broken_stall_reaches_the_cap_one_tick_earlier`, first part: RP @10 with
  the mark -> RP @9 without it; the second part keeps its result).
- Code: `OverrunHold` (rules 1-16) and `AlertGate` (rules 17-18) in `overrun.rs` and
  `outage_alert.rs`; `TickClass` (`tick_class.rs`) from `Paths::record` and
  `PathClassifier::own_activity` (rule 19). D3 needed no change in `PathClassifier::feed`: an own
  bad tick already reset the candidate. f3 was done in task 0340
  (`a_recovery_counts_ok_and_degraded_ticks_together`).

## Review r1 fixes (2026-12-07)

- Opus f1 = neon f2: a confirmed outage holds a verdict of another layer until `d` evidence ticks
  came after the last late tick (`OverrunHold::confirmed_tick`). Rows R19, R20.
- neon f1: a path that is not comparable (`PathState::is_comparable`) is no evidence
  (`TickClass::with_path`). Row R21.
- neon f3 (first part): an own tick does not reset `late_in_row` (D3). Row R22. R7 changes:
  mark from 9 -> 6, hs @19 -> @16 (the 6th late tick in a row is past the hold).
- Opus f3: the harness and `Paths::record` share `paths::take_part` and `note_link`.

## Follow-ups

- 0362: alert time across layer changes.
- 0363: flapping outage across sparse stalls (also r3 Opus f1 = neon f2).
- 0364: the stall mark in the live verdict.
- 0365: explicit modes and one shared tick step (arch review 8), before 0362-0364.
