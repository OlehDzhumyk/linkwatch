---
id: 0317
title: "1.0 A1: one live one-path fact read by the alert, the headline, the advisor and the web"
status: doing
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

- [ ] `LiveSnapshot` carries `one_path`, written once per tick from `classify::one_path(&states)`.
- [ ] The headline, the advisor, `/api/status` and the web hero read it; `one_path_item` in
      advice.rs and `onePathCaveat`/`adviceAskedFor`/the hero advice fetch in now.ts are deleted.
- [ ] A table test with both cases above fails on the current code for each surface it covers.
- [ ] The verdict/tests.rs row that locks in case B is corrected (Golden-change trailer if a golden
      file changes); advice.rs tests move to `advice/tests.rs` and get one assert per id again.
- [ ] Second-family review (verdict logic). EN and UK texts; ts-rs bindings; `dist`.

## How to check

`sh scripts/verify-changed.sh` in Docker; each new test fails on the code before the fix (mutation).
