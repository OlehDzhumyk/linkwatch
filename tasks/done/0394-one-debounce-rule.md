---
id: 0394
title: One debounce rule for the classifier, the on-time shadow and the oracle
status: done
priority: p2
size: s
depends: 0371
branch: t3/w18-0394
---

## Why

Review 0371 r1 f1 (should CONFIRMED): the debounce rule is in three places: lw-core
`PathClassifier::debounce`/`is_recovery` (`classify.rs:113-156`), `crates/lw-run/src/tick/on_time.rs:32-52`
(`OnTimePath::feed`) and the oracle shadow (`stall_oracle/shadow.rs:42-62`). A later edit of one copy makes
the on-time verdict differ from the shown verdict; then `proof_gate.rs:154` never proves after a stall and
the urgent alert is lost. The sweep cannot see it (its shadow is a copy). Kind: refactor. Model: Opus.

## Done when

- [x] A pure `Debounce` in lw-core classify, used by `PathClassifier` and `OnTimePath`.
- [x] The oracle keeps an independent copy on purpose, or uses the same struct and says why the oracle
      stays independent (spec section 7).
- [x] Sweeps unchanged: small in CI, deep run once (paste the result).

## How to check

`ak check fast`; full CI; deep sweep in local Docker.

## Result

- `crates/lw-core/src/classify/debounce.rs`: the one `Debounce` (own bad tick resets the candidate,
  `ok`/`degraded` count as one recovery, leaving `Unknown` needs no debounce). `PathClassifier` and
  `OnTimePath` use it; `OnTimePath` still skips late ticks.
- The oracle keeps its copy (`stall_oracle/shadow.rs`, spec section 7). Two CI tests compare it with
  `Debounce`: on every path tick of the small sweep, and on every word of 6 ticks of `ok`,
  `degraded`, `lan_down`, `wan_down` (own or not), d 1..=6 (the sweep letters give no `degraded`
  tick). Mutations checked and reverted: `count > ticks` fails both; no recovery merge fails the
  word test.
- Named rows C17-C22 (0371 reviews). C22 `D3 S D O D O D [SDSOD]5`: base and real step send no
  urgent alert; the review's u@13 was a hand trace of the old head (coordinator decision: want None).
- Deep sweep (local Docker, debug, once): 392448 cases, 17549184 ticks; copy equal on every tick;
  real step and candidate P1-P4 = 0; OfTickLayer P3 3166 P4 1205; InstantLayer P3 782 P4 17916;
  NoMajority P3 4803; RunOnly P4 1012; RecentOnly P4 2610. Small sweep: 6048 cases, all P = 0.
