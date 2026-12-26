---
id: 0629
title: "Platform signals 4: a missing signal lowers the certainty of the analyzer"
status: todo
priority: p3
size: l
depends: 0628, 0655, 0659, 0865, 0866
branch:
---

## Why

Task 0405: a Mac or Windows host gives fewer signals than Linux. A missing signal must read as "unknown", never as "good".
The owner accepted the spec `docs/design/platform-signals.md` on 2026-12-22 (option a for D1 to D5). This is item 4 of its section 8.
Rules from [docs/design/feature-interaction.md](../docs/design/feature-interaction.md) (S9, S13, X8): one suspect family is missing only when all its members are missing (watchdog,
crash dump, `driver_reset`, `driver_reset_soft`). "No signal set" means the signals that existed at task 0626; a later signal is then "not recorded".

Owner 2026-12-26: after 0865 and the stop point of 0866 ([docs/design/analysis-concept.md](../docs/design/analysis-concept.md) section 8). If the judge stays, the suspects of this task are its rows.

## Done when

- [ ] Item 4 of section 8 is built as the spec says; the item names its files.
- [ ] Each row of the column "The row that fails without it" is a test, red without the change.
- [ ] A missing busy share and a busy channel give one line, not two. The headline names the missing signals (`inconclusive_signal` of task 0655).
- [ ] A Mac session with no outage has one calm sentence (S13), not a list of missing signals.
- [ ] A Linux session gives the same result as before.
- [ ] No golden file changes; the check with the private sessions passes.
- [ ] The strict guard of 0632 stays in front of the new rules until task 0754 removes it. The tests of this task call the rules without the guard.

## How to check

The tests of item 4; the checks of AGENTS.md "Verifying".
