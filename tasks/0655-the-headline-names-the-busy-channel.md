---
id: 0655
title: "The headline names the busy channel, the full channel and the weak signal"
status: todo
priority: p3
size: m
depends: 0636, 0657
branch:
---

## Why

Task 0636 finds the busy channel, but the first sentence stays "19 incident(s) could not be attributed — see the limits listed in the report."
A person reads this sentence first, and it says nothing. Scenarios S1, S2, S7, S14 of [docs/design/feature-interaction.md](../docs/design/feature-interaction.md); texts in its section 9.
Only `verdict::headline` makes the headline.

## Done when

- [ ] New codes `inconclusive_busy` (much busier than usual), `inconclusive_full` (the fixed limit, or own traffic in it), `inconclusive_weak`, and `wifi_busy` (a good cable, and the busy channel is the cause).
- [ ] One rule: the code needs its reason in more than half of the inconclusive incidents. Else the sentence of today stays. Each number is from the incidents that it counts.
- [ ] The sentence says "likely" only when others filled the channel. It never names a source of the load, and never the neighbours.
- [ ] Hard case: one network outage and 19 inconclusive ones. The headline names the network outage; `f_busy_raised` still names the busy time.
- [ ] One row of an incident has one line for the router and the line together. The note `c_busy` comes only without a cause that says the same.
- [ ] The code can take one more reason, a missing signal (`inconclusive_signal`), without a new rule. Task 0629 uses it.
- [ ] D1 of the document: an outage with `network`, `low` on Wi-Fi without a busy share has the line "Channel load: not read. A busy channel is not excluded."
- [ ] Every surface: headline list, Markdown, web texts, support pack, advisor, alerts; English and natural Ukrainian. No new layout in the web UI.
- [ ] S1 and S14 give exactly the text of the document (red on master). Each changed golden entry is explained.
- [ ] From 0623: Wi-Fi and a cable fail at the same layer beside a healthy third path. The headline of `mixed` is true for both cases, in each language, and it blames no layer. The verdict does not change.

## How to check

Table test with the scenarios; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
