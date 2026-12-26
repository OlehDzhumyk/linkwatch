---
id: 0659
title: "An adapter that stops is one fault with one line, also when its driver reports it late"
status: todo
priority: p2
size: m
depends: 0650, 0656
branch:
---

## Why

A driver notices a stopped adapter only after a waiting time, and then it resets the adapter. So the reset comes 5 s or more after the start of the
outage. The rule of today says "a consequence, not the cause" and blames the network. [docs/design/feature-interaction.md](../docs/design/feature-interaction.md): S3, X2, X3, X8.
Step 1 of task 0600 must be merged first (not the whole task): it brings `driver_reset_soft`.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): start after step 1 of 0600 is merged (not after all of 0600).

## Done when

- [ ] Watchdog, crash dump, `driver_reset` and `driver_reset_soft` are one family. The strongest sign gives the one evidence line; the seconds never add up.
- [ ] A watchdog count that grew says that the adapter had stopped before. Its window goes back by the waiting time of the kernel (from task 0650) and one reading interval. A reset that follows belongs to it.
- [ ] Without a watchdog count the offset rules of `driver_reset` stay as they are.
- [ ] The router answered in the bad ticks: no blame of the adapter. Another path failed too: no blame, except when the adapter of *each* failed path went away at the start (one dock or hub, H27 of HOST-ISOLATION-SCENARIOS). Today two such adapters give `router_problem`, `high`. Control H28: one reset only, or a late reset, is network.
- [ ] A carrier loss in the same tick as "interface gone" is a part of the reset and does not contradict it.
- [ ] The family is "not known" only when none of its sources can be read. A session without the field gives the same result as before.
- [ ] S3 gives the text of the document, with a control row without the count. Each changed golden entry is explained.
- [ ] From 0650: the window goes back by the waiting time, its check and one reading interval of 10 s. Before kernel 6.10 the count can come about 11 s late with the default of 5 s (from the kernel code, not measured). A driver can change the time.
- [ ] From 0650: a count alone does not clear the network. Pause frames of a switch can possibly stop a queue too (by reading, not tested). A total of 0 with `meaning: not_known` is no evidence.
- [ ] Review 0650 round 2, f1 and f2: `grew` can be too low, never too high. A counters line that the full store queue dropped takes its growth away: compare `total` too. A restart in a gap that grows past the old value is not seen. One sentence in `docs/CONTRACTS.md`.

## How to check

Table test; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
