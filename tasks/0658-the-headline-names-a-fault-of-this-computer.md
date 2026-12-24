---
id: 0658
title: "The headline names an outage that this computer caused"
status: todo
priority: p3
size: s
depends: 0655
branch:
---

## Why

With a cable and Wi-Fi the report says "Network stayed healthy (1 observer-host incident(s) excluded)." A person does not know these words.
With one path it says "Monitoring a single path cleanly" and does not name the outage (`verdict/single.rs`).
Scenarios S2, S3, S7 of [docs/design/feature-interaction.md](../docs/design/feature-interaction.md).

## Done when

- [ ] With no network incident the headline says "The network was healthy. This computer caused {n} outage(s): {reason}." The reason is the main suspect of most of these incidents, in plain words.
- [ ] The sentence says "caused" for a strong or confirmed suspect, and "probably caused" for a weak one.
- [ ] One path: the same sentence (`single_host`), not "cleanly" (red on master).
- [ ] Inconclusive incidents come first in the headline; then one finding names the outages of this computer (`f_host_incidents`).
- [ ] Different reasons with no majority: the sentence without a reason, and the table names them.
- [ ] Every surface; English and natural Ukrainian. Each changed golden entry is explained.

## How to check

Table test; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
