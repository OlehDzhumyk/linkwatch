---
id: 0666
title: "A busy time of more than 24 h is the new usual level"
status: todo
priority: p3
size: s
depends: 0636
branch:
---

## Why

After a move of the computer or of the access point, the channel can be busier for good. The rule of 0636 would then blind each outage for days. X13 of [docs/design/feature-interaction.md](../docs/design/feature-interaction.md). The 24 h are an estimate.

## Done when

- [ ] A raised level that lasts more than 24 h becomes the usual level of that frequency; the report says it one time.
- [ ] Control: a busy evening of 6 h stays "busier than usual". Two busy evenings do not add up to 24 h.
- [ ] ADR 0025 has the rule.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

The rows above, each red without the change; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
