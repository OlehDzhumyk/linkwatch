---
id: 0317
title: "1.0 A1: one live one-path fact read by the alert, the headline, the advisor and the web"
status: done
priority: p1
size: m
depends: 0300
branch: t3/architecture-review-task-0317
---

## Why

Architecture review of the 0300 range (2026-12-06, must, CONFIRMED;
`.git/handover/1-0-arch-review.md`). ADR 0010 rule 3: every surface shows the router caveat when
only one path proves the layer. Four rules decide "one path" today: the alert
(`classify::one_path(&states)`, tick.rs), the advisor (`is_comparable` count over all ifaces,
advice.rs:352; the web hero reads it, now.ts:18-38), the headline (`OnePath::single`, ifaces with
ticks) and offline (`PathContext.alone`).

- Ethernet only plus a Wi-Fi adapter that never associated: the alert has the caveat, the advice and
  the hero do not.
- Wi-Fi alone after a cable that was measured earlier is unplugged: the alert and the advice have
  the caveat, the headline says `internet` without it (a verdict/tests.rs row locks this in).

## Done when

- [x] `LiveSnapshot` carries `one_path`, written once per tick from `classify::one_path(&states)`.
- [x] The headline, the advisor, `/api/status` and the web hero read it; `one_path_item` in
      advice.rs and `onePathCaveat`/`adviceAskedFor`/the hero advice fetch in now.ts are deleted.
- [x] A table test with both cases above fails on the current code for each surface it covers.
- [x] The verdict/tests.rs row that locks in case B is corrected (Golden-change trailer if a golden
      file changes); advice.rs tests move to `advice/tests.rs` and get one assert per id again.
- [x] Second-family review (verdict logic). EN and UK texts; ts-rs bindings; `dist`.

## How to check

`sh scripts/verify-changed.sh` in Docker; each new test fails on the code before the fix (mutation).

## Result (2026-12-06, 1.0 lead thread 2)

- The monitor writes the pair (verdict, one path) held together over late ticks
  (`OverrunHold::verdict` is generic). `verdict::headline` takes `Option<LiveVerdict>`; with a live
  verdict only the live fact decides the caveat (`OnePath.live: Option<bool>`).
- Deviation: `one_path_item` stays as a 3-line advice item that reads
  `LiveSnapshot::router_not_excluded()`; its own count is deleted. ADR 0010 rule 3 names the advice
  `verdict_one_path` as a surface, so the item stays. `/api/status` adds `router_not_excluded`.
- Mutations (Docker): old `says` rule, old advisor count, a constant web fact: each new table fails.
- Not covered by a test: the wiring in `tick_loop` itself (no test harness for the loop). The pair is
  one local value, and `a_late_tick_holds_the_one_path_fact_with_the_verdict` tests the hold.
- Second-family review (gemini-4-neon) round 1: 2 must, 1 should, 1 nit, all fixed. Round 2: no
  must; 2 should in the hero check (an evidence headline such as `dhcp_server_changed`; a status
  without the new field), both fixed; the UI demo status files get `router_not_excluded`.
- Follow-up (should, not done): `LAYER_CODES` in now.ts copies the four layer codes of
  `verdict::one_path::headline`; no test keeps them equal, and the UI has no unit test harness.
