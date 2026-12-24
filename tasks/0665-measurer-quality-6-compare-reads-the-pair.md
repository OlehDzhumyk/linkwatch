---
id: 0665
title: "Measurer quality 6: `compare` shows the offset of a pair"
status: todo
priority: p3
size: m
depends: 0661, 0662, 0664, 0701
branch:
---

## Why

Step S6 of [docs/design/measurer-quality.md](../docs/design/measurer-quality.md). The offset stands next to the raw numbers and does not change them.

## Done when

- [ ] Halves of +10 and +2 dB give 6 ± 4. The same pair with a new kernel gives "no longer valid". No number of a row changes.
- [ ] A pair is valid only when the antenna test (Q3) has the same result at both times (X14 of feature-interaction.md).
- [ ] The CLI and the web API use one function.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

The rows above, each red without the change; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
