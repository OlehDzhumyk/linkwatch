---
id: 0754
title: "Platform signals 8: the fine rules replace the strict guard of 0632"
status: todo
priority: p3
size: s
depends: 0629, 0630, 0631, 0632
branch:
---

## Why

Owner 2026-12-23: task 0632 was split, so that a Mac can record before the analysis is ready. Its strict guard blames nobody in a limited session.
When rule M18 (0629), `compare` (0630) and the other surfaces (0631) are ready, the guard hides true answers.

## Done when

- [ ] The guard of 0632 is gone. Tasks 0629 to 0631 build their rules behind it; no rule exists twice.
- [ ] Each row of the column "The row that fails without it" in items 4 to 6 of section 8 (`docs/design/platform-signals.md`) is green with a really written set.
- [ ] Scenarios S9 and S12 of [docs/design/feature-interaction.md](../docs/design/feature-interaction.md) are green with a real written set: Linux and Mac, and an old session.
- [ ] From 0405: a session without `driver_reset` cannot clear the observer; the result is inconclusive, not network.
- [ ] A Linux session gives the same result as before. No golden file changes.

## How to check

The rows above; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
