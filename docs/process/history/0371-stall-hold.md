# 0371: the host-stall hold of urgent outage alerts (design)

Status: approved by the owner 2026-12-08 (the recommended answer of each question of section 9);
implemented on `t3/w15-0371` (section 7). Task: `tasks/done/0371-debounced-only-bad-path-under-stall.md`.
Base: 10e6dbd. Check: `crates/lw-run/src/tick/stall_oracle/` (section 7).
Values: d = `debounce_ticks`, min = `alerts.min_outage_s`, settle = 2(d-1),
cap = `MAX_HELD_OVERRUN_TICKS` + settle. Letters of a tick (two paths, `wlo1` and `eth0`):
O ok, D both dead, W `wlo1` dead, H `eth0` dead, U gateways answer and the internet is dead,
S late with both dead (a host stall), L late with both up (LATE_OK), N our scan on `wlo1` with
`wlo1` dead, X our scan on `wlo1` with both dead. `D5` = five D ticks; `[SWW]8` = SWW eight times.
Tick numbers start after ten O ticks, as in the 0343 table.

## 1. Result in short

Keep the base hold as it is: the shown verdict, the stall mark, the pins and every row stay. Add
one gate to the urgent alert: after a host stall, the urgent alert goes only for a layer that the
on-time ticks prove. The proof is a pure window rule over a shadow debounce (the real debounce
rule, fed with the on-time ticks only) and two counts (evidence ticks against late ticks). No new
mode, no window that grows with d, no clamp: the rule holds for every d and every min.

## 2. Cases (one row per case)

d=3, min=10 unless the row names others. Base and 27fe17b: the first urgent alert of the real
step (`u@t`, none: no urgent alert in the input) and the property that the check finds broken
(section 7). Wanted: the candidate rule (section 5); it keeps the oracle on every row.

| # | Case | Input | Base | 27fe17b | Wanted |
|---|------|-------|------|---------|--------|
| C1 | Why 1: a layer made by late ticks | `D5 O [SWW]8` | u@13 RP: P3 | none | none (truth: Wi-Fi) |
| C2 | Why 2: Confirmed(Weak) --OK--> Idle | `D3 S5 D S3 O D` | u@13: P3 | none | none |
| C3 | r3 (a): pin after the last late tick | `D9 S5 D S D S D20` | u@14 | u@33: P4 | u@14 (bound 16) |
| C4 | r3 (b): a 67 % stall run | `D3 [S5 O S3 D3]5` | u@14: P3 | u@14: P3 | none |
| C5 | r3 (b) with min=60 | same | u@62: P3 | u@62: P3 | none |
| C6 | r3 (c): EvidenceUnderOwn after a K-assisted layer change | `H7 S3 H H X` | u@12 RP: P3 | u@12 RP: P3 | none (truth: wired) |
| C7 | r3 (d): d=5 | `D5 S5 D S5 O3 D [O4 D]5` | u@19: P3 | u@39: P4 | u@24 (first proof) |
| C8 | r3 (d): EvidenceUnderOwn, d=3 | `H3 S3 H X H S3 D20` | u@12: P3 | u@27: P4 | u@14 (first proof) |
| C9 | r3 (d): d=9, min=60, no late tick | `D9 [O8 D]12` | u@71 | none: P2a, P4 | u@71 |
| C10 | two paths, two layers after a stall | `D3 S [WH]12` | u@12 | u@12 | u@12 (RP: no path recovers on time) |
| C11 | LATE_OK inside an outage | `D3 [L D D]10` | none | none | none, as base |
| C12 | LATE_OK after a stall | `D5 S3 L3 W20` | u@23 | u@23 | u@23 |
| C13 | a long stall-heavy start | `D3 [S5 D]6 D30` | u@52 | u@52 | u@52 (the recent window proves RP) |
| C14 | a stall before min | `D8 S5 D20` | u@13 | u@15 (in the bound) | u@13 (run count 7 > 5) |
| C15 | on-time flapping after a stall | `S5 [WH]15` | u@17 RP: P3 | u@17 RP: P3 | none (no path is bad on time) |
| C16 | rows R6, R10 (I2b), R11 (I2), R12, R13, R19, R31, R49, R50, R54 | 0343 table, round-3 rows | the row tick | the row tick (R54: u@17, in the bound) | the row tick: 12, 12, 12, 21, 27, 12, 16, 12, 12, 15 |

## 3. Definitions

Each tick t has: late(t) (`Late::host_late`), per path the instant state and our own activity,
and the class of the base (`ClassOf`: evidence, own, good).

- **E(t)**: t is on time and its class is evidence. **G(t)**: on time, class good.
- **Shadow debounce**: per path, the rule of `PathClassifier::feed` (d equal bad ticks to move,
  good ticks count together as recovery, an own bad tick resets the candidate). It takes the
  ticks on time only; it skips every late tick (a late good tick too, see C11 and question 5).
  **shadow(t)** = `classify::verdict` of the shadow states. It is the verdict that the on-time
  ticks alone give: a path bad only in its real debounced state (late ticks made it bad) is good
  here. This is the "tick fact" of the task file.
- **s(t)**: the first tick of the current failing run of shadow(t), across layer changes (as
  task 0362 for the outage time); none while shadow(t) does not fail.
- **clean(t)**: no late tick since the last d ticks G in a row (and t is not late). After d
  good ticks on time both real debounced paths are good, so on a clean tick the real debounced
  states equal the shadow states.
- **long(t)**: s(t) exists and t - s(t) >= min.
- **run(t)**: in the ticks s(t)..=t, the ticks E outnumber the late ticks.
- **recent(t)**: in the last min ticks (t-min+1..=t), the ticks E outnumber the late ticks.
- **Proof(t, X)**: shadow(t) = X, long(t), and run(t) or recent(t).
- **B** (the reference): a frozen copy of the base step (`OverrunHold`, `OutageAlert`,
  `ClassOf`, `VerdictTrack::step` of 10e6dbd). **B.ready(t)**: the base gate is `Network`, the
  shown verdict fails and t - `outage_since` >= min (the urgent alert would go if none were open).

## 4. Oracle

For a system H (the live step), on every input, for every d >= 1 and every min in 5..=86400:

- **P1.** No urgent alert on a tick whose shown verdict has the stall mark.
- **P2a.** While no late tick has come yet (ticks 0..=t), H shows the same verdict and mark and
  sends the same alert as B at t. Own ticks are included: no delay after our own scan or speed
  test (owner 2026-12-07).
- **P2b.** On a clean tick, H sends an urgent alert only where B.ready(t).
- **P3 (observer rule).** On a tick that is not clean, an urgent alert that names X needs
  Proof(t, X).
- **P4 (delay rule).** Let o be the first tick with B.ready(o) and (clean(o) or
  Proof(o, B.shown(o))). The bound is o; when the last late tick l before o is less than d ticks
  before it (o - l < d), the bound is l + d (a delay of at most d-1 ticks right after a host
  stall, R54). At the bound, H has an urgent alert of this failing run of B: sent in
  B.bad_since(o)..=bound (the first tick of the run, task 0362). An urgent alert sent before a
  mark cleared stays open; `outage_since` moves at the clear, so it is not the start here.

Limits of P4 (stated, checked as such): only the first o of a run; no verdict when the run ends
before the bound or when the shown verdict of B stops failing before it.

The "window" of the delay rule is the clean window, not the last min ticks. C15 shows why: no
late tick in the last 10 ticks, the base sends urgent RP@17, and the on-time ticks never show a
bad path (each path is bad on every other tick). Sending as base there breaks P3.

## 5. Rule: the proof gate

The hold, the mark, the pins and the shown verdict stay as on base. The urgent gate changes:

- base gate `HostStalled` or `Closed`: unchanged.
- base gate `Network` and clean(t): `Network` (base).
- base gate `Network`, not clean, Proof(t, shown verdict): `Network`.
- base gate `Network`, not clean, no proof: `Closed` (no outage alert in this tick).

Why it keeps the oracle (the check confirms it, section 7):
- P1, P2b: the gate only closes; a `Network` gate never has the mark, and the urgent alert still
  needs a failing verdict that lasted min since `outage_since`.
- P2a: with no late tick yet every tick is clean, so the gate is the base gate.
- P3: the gate is P3.
- P4: at o the base gate is `Network` and the alert is long; the gate is open by the definition
  of o. The candidate sends at o unless its urgent alert of this outage went before: no delay.
  For the candidate, P4 follows from its gate. P4 is there to judge the implementation and the
  other rules: 27fe17b and five simpler rules break it (sections 7, 8).
- No window or count depends on d, and min only sets the recent window: every d and every min of
  the config keep P1-P4. Memory: a ring of min ticks (at most 86400 entries of 2 bits).

## 6. Transition table

State: per path the shadow state and its candidate (state, count); the stall flag and the count
of good ticks in a row g; s; the counts of E and late ticks since s; the ring of the last min
ticks (E, late, other). The base hold has its own table (task 0365); it does not change.

| # | Tick | Stall flag, g | Shadow of a path | s and counts | Gate (base `Network` only) |
|---|------|---------------|------------------|--------------|----------------------------|
| T1 | late, path bad | set, g = 0 | skip | late += 1 | base is `Closed` |
| T2 | late, path good | set, g = 0 | skip | late += 1 | base is `Closed` |
| T3 | on time, E | g = 0 | feed | E += 1 | clean or proof: open; else close |
| T4 | on time, own | g = 0 | feed (own bad: candidate reset) | none | base is `Closed` |
| T5 | on time, G | g += 1; clear at g = d | feed | none | base is `Closed` |
| T6 | shadow verdict starts to fail | - | - | s = t, counts from t | - |
| T7 | shadow verdict stops failing | - | - | s = none | - |

Every tick also enters the ring and leaves it after min ticks. T6 and T7 come after the feed of
the tick; a layer change of a failing shadow verdict keeps s.

## 7. Exhaustive check

`crates/lw-run/src/tick/stall_oracle/`, one line in `crates/lw-run/src/tick.rs`. It drives the
real step (the path step of the tick loop `PathSet::feed`, then `VerdictTrack::step`;
`stall_oracle/head.rs`), and over the same inputs the reference step and the gate rules (the
candidate of section 5 and the simpler rules of section 8). The reference step
(`stall_oracle/reference.rs`) is `VerdictTrack::step` without the proof gate: the live hold
`OverrunHold` and the live alert `OutageAlert` with a `GateRule` as the urgent gate. The oracle
judges each run.

Task 0392 retired the frozen base step B (`base_step.rs`, `base_hold.rs`), the "copy" check
against it, the gate rule `KeepWeak` (it changed the hold itself) and the split of the pin event
into a weak-cap pin and a settle-cap pin. The results below from before task 0392 name them. The
reference and the real step share `OverrunHold` and `OutageAlert`, so this check cannot fail for a
change of the hold or the alert alone; the recorded tables guard those (`tick/stall_tests/`,
`tick/stall_tests.rs`, `tick/overrun_tests.rs`).

- Parameters: d in 1..=6; min 5 (small), 5 and 10 (deep); two paths (layers Wi-Fi, wired, router,
  upstream); EvidenceUnderOwn (X); LATE_OK (L).
- Space per (d, min): prefix (none, or D, W, H for d or cap ticks), body (each word of the letters
  O D W H S L N X up to 2 letters (small) or 3 (deep), repeated to cap + 2 ticks, and in the deep
  space also alone), tail (D, O; deep also W, H) of cap + clear + min + 2d ticks: long enough for
  the weak cap, a pin, the mark clear and the bound.
- Named inputs: every case of section 2, the rows with their base alert tick, and the input of
  each simpler rule.
- It also checks that the real step equals the reference step with the candidate gate on every
  tick, and that every d reaches each event of the hold: pin (at the weak cap or at the cap of a
  settle window), late-run mark, mark clear, pin left.
- Limits: the sweeps take d 1..=6 and min 5 and 10; C5 and C9 add min 60 and d 9. Other values
  of min rest on section 5 (min only sizes the recent window and the outage time).

Run (CI host; the ignored tests fail on base or take the deep sweep):
`cargo test --locked -p lw-run --lib stall_oracle -- --include-ignored --nocapture`

Results on base 10e6dbd (CI host, debug, 64 s). Tests: 5 ok; 2 fail, both marked "fails on
base". Cases are inputs (one d, one min); `@t` is the tick of the violation.

```
small: 6048 cases, 282960 ticks; deep: 392448 cases, 17549184 ticks
copy: the real step equals B on every tick (small and deep)
reach, deep (cases)  d=1   d=2   d=3   d=4   d=5   d=6
  WeakPin            504  4654  8576  9292  9292  8892
  SettlePin            0   832  2292  2900  2548  2832
  LateMark           784  1344  1488  1680  1680  2240
  Clear             1118  6988 12340 13880 13528 13812
  PinLeave           504  5486 10576 12192 11840 11724
  (small: every event for every d, except SettlePin for d=1)
real step, deep: P1 0, P2a 0, P2b 0, P3 12726, P4 0 (small: P3 122, the others 0)
  P3 e.g. d=1 min=5 `S X W17` @6: urgent WifiProblem; on time long false
candidate, small and deep: P1 0, P2a 0, P2b 0, P3 0, P4 0
simpler rules, deep: OfTickLayer P3 3166, P4 1205; InstantLayer P3 782, P4 17916;
  NoMajority P3 4803; RunOnly P4 1012; RecentOnly P4 2610; KeepWeak P2a 9292, P3 14222, P4 1001
named, real step: P3 on C1 C2 C4 C5 C6 C7 C8 C15; nothing on C3 C9-C14 C16
```

Results on `t3/w8-tick` 27fe17b (the same module, copied in a temporary worktree, removed
after). Tests: 3 ok (the candidate tests); 4 fail (both sweeps, both real-step tests).

```
reach: as on base (the events are counted on B)
copy: the real step differs from B for every d (the branch changes the step), deep cases:
  d=1 12, d=2 3648, d=3 7144, d=4 7746, d=5 7870, d=6 7418
real step, deep: P1 0, P2a 10671, P2b 0, P3 10681, P4 14013 (small: P2a 110, P3 90, P4 142)
  P2a e.g. d=2 min=5 `D W X H21` @3: shows WifiProblem, B RouterProblem (no late tick)
  P4 e.g. d=2 min=5 `D S X H21` @8: bound 8, first urgent 9
candidate and simpler rules: as on base (they run on B, not on the real step)
named, real step: C3 P4 (u@33, bound 16); C4 C5 C6 P3; C7 P4 (u@39); C8 P4 (u@27);
  C9 P2a and P4 (no urgent; B u@71); C15 P3; nothing on C1 C2 C10-C14 C16
```

Results on t3/w15-0371 (the proof gate in the live step: `tick/proof_gate.rs`, `tick/on_time.rs`;
local Docker, image `deskd-dev-check`, debug, 58 s for all 118 tests of lw-run). Since this branch
the copy check compares the real step with the frozen base step under the candidate gate (the real
step is that rule). The real-step tests are no longer ignored, except the deep sweep. Tests: 8 ok.
B was not refreshed: on 352b468, before the change, the real step equalled B on every tick (small
and deep), with the same counts as on 10e6dbd above. B now uses its own frozen copies of
`MAX_HELD_OVERRUN_TICKS` and `STALL_CLEAR_ON_TIME_TICKS` (5 and 5, as at 10e6dbd).

```
small: 6048 cases, 282960 ticks; deep: 392448 cases, 17549184 ticks
copy: the real step equals B with the candidate gate on every tick (small and deep)
reach: as on base 10e6dbd (the events are counted on B)
real step, small and deep: P1 0, P2a 0, P2b 0, P3 0, P4 0
candidate and simpler rules: as on base 10e6dbd
named, real step: no violation; first urgent alert = "Wanted" of section 2 on C1-C16
  (C7 u@24, C8 u@14, C9 u@71, C10 u@12, C13 u@52, C14 u@13; none on C1 C2 C4 C5 C6 C11 C15)
```

## 8. Why each simpler rule fails

Each row is a gate rule in the check (`GateRule`, `stall_oracle/reference.rs`), with the input
that breaks it (`named::SIMPLER_BREAKS`, test `each_simpler_rule_breaks_the_oracle_on_its_input`).
The row "the weak count kept over one O" was the rule `KeepWeak`; task 0392 removed it from the
check, so its row is a record only. The last row is the real step of 27fe17b (section 7), also a
record only. The candidate keeps the oracle on each input.

| Rule | Input | Breaks | Why |
|------|-------|--------|-----|
| the base gate | C1, C2 | P3 | it counts late bad ticks in the layer and in the evidence |
| the layer of `of_tick` (real debounced states) | C1 | P3 | late ticks keep `eth0` bad: RP |
| the layer of the instant states of the tick | C10 | P4 | W and H in turn: the tick never names RP |
| the shadow layer, no count | C2 | P3 | 3 evidence ticks against 8 late ticks since s = 2 |
| the run count only | C13 | P4 | 7 evidence ticks against 30 late ticks: no proof before tick 62, bound 52 |
| the recent count only | C14 | P4 | 5 late ticks in the last 10: u@18, bound 15 |
| the weak count kept over one O (task 0371 "Done when") | C1 | P3 | the layer is still the one of the late ticks; it also changes the shown verdict with no late tick (P2a, `D2 O W21`, d=2) |
| a window of d*d ticks, clamped to 64 (27fe17b) | C3, C7, C9 | P4, P2a | it waits for a window that grows with d: u@33 (bound 16), u@39; for d=9 the clamp loses the alert of C9 |

The deep counts of each rule are in section 7.

## 9. Open questions for the owner

1. No proof after a stall: the spec sends nothing (`Closed`). The other choice: send the marked,
   not urgent alert, and show the mark on the live verdict while there is no proof (more rows
   change). Recommended: `Closed` first; the mark is a follow-up task.
2. The live view keeps the base verdict: in C1 it shows RP without the mark until the pin.
   Only the alert changes here. Recommended: accept for this task.
3. Proof uses run or recent. Recent alone is simpler but breaks P4 (C14); run alone breaks P4
   (C13). Recommended: both, as specified.
4. P4 checks only the first allowed tick of a run. A later outage in the same run has P2 and P3
   only. Recommended: accept; a later outage starts with its own `outage_since`.
5. A late good tick (L) is skipped by the shadow and counts as a late tick. A first draft fed
   it to the shadow as a recovery: with d=1, `D L D17` then restarted the shadow run at L, and
   the base alert became a P3 violation with no doubt about the layer. Recommended: skip it (the
   answer came, but not on time).
6. P4 measures the delay from the first proof, not from the base tick. Where the base sends
   before the on-time ticks prove the layer, the candidate is later than base by more than d-1
   ticks: C7 (19 to 24), C8 (12 to 14). P3 forbids the base tick there. Recommended: accept;
   the delay rule ("no late tick in the window") then holds with the clean window of section 4.
7. After a stall, our own ticks do not count for min: in `S X W17` (d=1, min=5) the scan tail
   (3 s) makes ticks 2-4 own, the base holds the verdict over them and sends at 6; the shadow run
   starts at 5, so the candidate waits for long (tick 10). With no stall, own ticks count as on
   base (P2a). Recommended: accept (a stall and our own scan together leave no evidence).
