---
id: 0703
title: "An unread link beside another path: the report, the live verdict and the hold agree"
status: todo
priority: p1
size: m
depends: 0628
branch:
---

## Why

Findings f2, f3, f4 and f6 of `reviews/2026-12-22-0628-claude-opus-5-6-r1.md`. No version stores an unread link before task 0632, so these results cannot occur today. This task must be closed before 0632.

## Done when

- [ ] f2: the rule 4 of `docs/design/platform-signals.md` 5.1 is corrected first. A path that reached the internet in one tick of the outage excludes a layer beyond the router. Input: Wi-Fi fails 10 ticks with its router answering, cable `ggggFggggg`: the report does not blame the internet. The present test row expects the wrong result.
- [ ] f3: one blind tick of the good path does not change the live verdict for one tick and gives no `verdict_change` event and no alert with another layer.
- [ ] f4: a path with an unread link whose internet probe has no answer is no live witness, also in its hold.
- [ ] The headline `all_ok_clean` ("All monitored paths are healthy") does not count a path that was never read or that never had link. One rule for both cases; an existing test keeps the present sentence for a cable without link.
- [ ] f6: the memory of `Witness` has a limit for a session of many days.

## How to check

A table of the live verdict and the report for the same ticks; each row red without the change. The checks of AGENTS.md "Verifying", private sessions. No golden file changes.
