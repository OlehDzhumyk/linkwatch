---
id: 0628
title: "Platform signals 3: a link that nobody read is not a link down"
status: done
priority: p3
size: m
depends: 0627
branch: t3/task-0628
---

## Why

Task 0405: a Mac or Windows host gives fewer signals than Linux. A missing signal must read as "unknown", never as "good".
The owner accepted the spec `docs/design/platform-signals.md` on 2026-12-22 (option a for D1 to D5). This is item 3 of its section 8.

## Done when

- [x] Item 3 of section 8 is built as the spec says; the item names its files.
- [x] Each row of the column "The row that fails without it" is a test, red without the change.
- [x] A Linux session gives the same result as before.
- [x] No golden file changes; the check with the private sessions passes (run by the coordinator before the merge).

## How to check

The tests of item 3; full CI; the private sessions (the coordinator, before the merge).

## State table

Written before the code. "Unread": `Sample.link` is `null`. "Failed": internet probes were sent and none answered.
"Blind tick": an unread link and failed probes (rule 2 of 5.1).

| # | Case | State of the tick | Coverage, hours, episode | Other readers |
|---|---|---|---|---|
| 1 | Unread, internet answers | `ok`, `degraded` or `dns_down`, from the probes | measured | The answer came through the link: the path had link in this tick |
| 2 | Unread, failed (also when the gateway answers) | `unknown` | `no_result`; not in the hour and band rows; not bad, no end of an outage | Does not say that the path had link |
| 3 | Unread, no internet probe was measured | `unknown` | as 2 | No failed probe: rule 5 decides about the witness, not rule 4 |
| 4 | Open outage, then blind ticks, then the link again | `unknown` for the blind ticks | The outage goes on over them; its start does not move | Live: the hold keeps the bad state, then `unknown`; the debounce leaves it |
| 5 | Good link, then unread, then down | from the probes, then `link_down` | as 1 or 2, then as today | One `LinkChange`, at the down tick, from the last link that was read |
| 6 | Wi-Fi before its first link in the run, unread, failed | `unknown` | `no_result` | A later `link_down` is still "no link", not a Wi-Fi failure |
| 7 | One blind tick between good ticks | `unknown` | 1 `no_result` tick; no episode | Live: no change of the state |
| 8 | Each tick of the session is blind | `unknown` | 0 measured ticks: no availability, never 100 % | No verdict and no witness |
| 9 | Case 15: Wi-Fi fails, Ethernet has a blind tick in the outage | - | Ethernet is not comparable: the cause comes from the Wi-Fi alone | Live: the held good state of Ethernet is no witness |
| 10 | Wi-Fi fails, Ethernet has only `no_result` ticks in the outage, the link was read | - | As 9 (rule 5, each platform) | One measured tick in the outage: comparable, as today |
| 11 | Traffic not read | - | No own-traffic tick and no stall load from it | Shown as "not known", never as 0 bytes |
