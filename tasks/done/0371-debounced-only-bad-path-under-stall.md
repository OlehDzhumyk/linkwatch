---
id: 0371
title: "A path bad only in its debounced state must not make an urgent layer during a host stall"
status: done
priority: p1
size: m
depends: 0363
branch: t3/w15-0371
---

## Why

Review 0364 Opus r1 f2, confirmed by the 0363 worker in round 2 (2026-12-07). Input (d=3, settle=4,
cap=9, min_outage_s=10): `DEAD x5, OK, [STALL, WIFI_DEAD x2] x8`. Late ticks keep `eth0` debounced bad
while its instant state is good. The shown layer becomes `router_problem` (truth: `wifi_problem`) and an
urgent `outage:router_problem` goes out @13; the stall mark comes only @21. The same class exists on
base in Confirmed mode: rule 24 shows `of_tick` of the held layer. The open case is written in the 0343
State table under "Open".

Second case (0363 worker round 3, neon r2 base note): Confirmed(Weak) --OK--> Idle drops the weak count.
`DEAD x3, STALL x5, DEAD, STALL x3, OK, DEAD` sends urgent `outage:router_problem` @13 on base and on
the merged code (6f74b1d).

## Done when

The approved spec `docs/design/0371-stall-hold.md` (owner 2026-12-08) replaces the first draft of
these items: the hold, rule 24 and rules 31/31b stay; only the urgent gate changes (spec section 1).

- [x] A tick fact says what the ticks on time alone show: the on-time state of each path
      (`tick/on_time.rs:OnTimePath`, the shadow debounce of spec section 3). After a host stall the
      urgent alert needs its proof (`tick/proof_gate.rs:ProofGate`, spec section 5); a path bad only
      in its debounced state is good in that view.
- [x] The input above sends no urgent `router_problem` and no other outage alert (spec Q1): row
      C1 of `stall_oracle/named.rs`. RED: base 352b468 sends u @13.
- [x] A real outage on on-time ticks (I2, I2b, R10, R11, R31) keeps its alert time: rows C16 (R6,
      R10, R11, R12, R13, R19, R31, R49, R50, R54). All 0343 table rows unchanged.
- [x] The second case sends no urgent alert, by the proof gate (spec section 8: the weak count
      kept over one OK tick breaks P2a and P3): row C2. RED: base 352b468 sends u @13.
- [x] Arch review 10 f5, f9, f10: done by 0381 (confirmed on 352b468: `Verdict::names_failure` in
      lw-model, the `overrun.rs` module doc, the `verdict/host_stall.rs` comment).
- The 0343 "Open" list: moved to Follow-ups (`tasks/done/0343-*.md` is not a file of this brief).

## How to check

`ak check fast`; full CI; local golden check (no golden change, or each entry explained).
Opus worker and Opus + neon review (observer rule, urgent alerts).

## Rounds 1-3 (branch `t3/w8-tick`, kept, not merged; owner 2026-12-07)

Three rounds on `t3/w8-tick` (heads cff3c72, bb771bc, 27fe17b) each ended with observer-rule musts
from Opus and neon (records: `reviews/2026-12-07-0371-*-r1.md`, `-r2.md`; round 3 in
`.git/handover/wave16/w8-tick-{opus,neon}-r3.md`). Each round added modes or classes (Lapsed,
KeptEvidence, EvidenceUnderOwn, C3), and each review found new inputs. Owner decision: merge 0354
alone; 0371 goes back to design, the oracle first.

Round 3 open findings on 27fe17b (d=3, settle=4, cap=9, min_outage_s=10 unless named):
- T5 pins on an on-time tick after the last late tick, so P4 is false:
  `DEAD x9, STALL x5, DEAD, STALL, DEAD, STALL, DEAD x20` gives u @33 (base u @14, bound 25).
- A 67 %-stall run sends an unmarked urgent alert (T14 removed, `evidence_run >= d` passes the rule):
  `DEAD x3, [STALL x5, OK, STALL x3, DEAD x3] x5` gives u @14.
- EvidenceUnderOwn completes a K-assisted layer change (regression from bb771bc):
  `ETH_DEAD x7, STALL x3, ETH_DEAD, ETH_DEAD, SCAN_DEAD` gives unmarked u router_problem @12.
- P4 fails for d=4..6 (W = d*d) and W is clamped to 64, which breaks P2 for d >= 9.
- The exhaustive check hard-codes d=3, min_outage 2, one path, no EvidenceUnderOwn or LATE_OK, and
  cannot reach a weak-cap pin or a mark clear.

Kept from the branch: the oracle text (0365 "Oracle"), `stall_tests/base_hold.rs` (both reviews:
a faithful copy of the base step), the rows R41-R55 with their inputs, and arch review 10 f5, f9, f10
(names_failure, module doc, host_stall comment), which are not part of the automaton.

Owner decision on alert delays (2026-12-07): with no late tick in the window, the urgent alert comes
as on base (no R26 delay after our own scan or speed test). A delay of up to d-1 ticks is allowed only
right after a host stall (R54).

## Design step (next)

- [x] 1. Spec first, no code: the oracle (P1-P4 plus the delay rule above) for every d in 1..=6 and
   every min_outage_s the config allows; the smallest automaton (or a pure window rule) that meets
   it; one transition table. Opus, design kind; the owner approves the spec.
   Done: `docs/design/0371-stall-hold.md` (a pure window rule, the proof gate). The owner approved
   it on 2026-12-08 with the recommended answer of each question of section 9.
- [x] 2. The exhaustive check is part of the spec: parameters d, min_outage, two paths with two
   layers, EvidenceUnderOwn, LATE_OK; lengths that reach the weak cap, a pin and its clear. It runs
   on the base and on `t3/w8-tick` 27fe17b and must find the findings above.
   Done: `crates/lw-run/src/tick/stall_oracle/`; both results in spec section 7. It finds every
   round-3 input on 27fe17b (P4, P3, P3, P4 and P2a).
- [x] 3. Then one worker implements it on a new branch from master, reusing the kept parts.
   Done: branch `t3/w15-0371`; results in spec section 7.

## Follow-ups

- Remove the 0371 case from the "Open" line of `tasks/done/0343-overrun-hold-on-a-shown-outage.md`
  (line "Open (review 0364 r1 Opus f2, now task 0371)"): fixed by the proof gate (rows C1, C2).
- Spec Q1 follow-up: after a stall with no proof, send the marked (not urgent) alert and show the
  mark on the live verdict.
- The debounce rule is in two places: `PathClassifier::debounce` (lw-core) and
  `tick/on_time.rs:OnTimePath::feed`. Extract one debounce type in lw-core that both use.
- With a probe interval other than 1 s, the recent window of the gate is `min_outage_s` ticks,
  not seconds (`proof_gate.rs:Recent`); `long` uses seconds. Decide if the window must be seconds.
