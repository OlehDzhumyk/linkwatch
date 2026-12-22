---
id: 0636
title: "A busy channel is judged against its usual level, not only against a fixed limit"
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Owner 2026-12-22: listening to the channel must be enough when no cable is possible.
In a recorded Wi-Fi session the channel is busy 0.1 % of the time (median). For 30 minutes it was busy 20 to 27 %,
with almost no own traffic. In ticks with 20 % or more, 7.9 % were bad; in the other ticks 0.15 % (most of it is one event).
The report did not name the channel: the blind and the cause need 70 %, the note 60 %, the stall rule 55 %, the finding a
median of 50 %. So the 19 outages of that half hour read as "network, low", with the signal drop only.

## Done when

- [ ] One rule in one place says "the channel was much busier than usual": against the usual level of the session, with an absolute floor, with little own traffic. Each number is a named limit with a reason. The fixed limits still hold for a channel that is always busy.
- [ ] An outage in such a time, on one Wi-Fi path, without proof beyond the router: the cause names the busy channel with both numbers (then and usual), and the router and the line are not judged.
- [ ] An outage with proof beyond the router stays as before (ADR 0010). A short peak, our own traffic, our own speed test or scan give no such cause.
- [ ] A session finding gives the time of the event, the busy share against the usual one, and the share of bad ticks in and out of it. It says "likely", and it does not name the source of the load.
- [ ] Every surface: headline, Markdown, web, support pack, advisor, alerts, English and Ukrainian.
- [ ] Each changed golden entry is explained.

## How to check

Table test with one row for each case; full CI; the local-Docker check with the private sessions.
