---
id: 0632
title: "Platform signals 7: the recorder writes the signal set (format 2); a limited session blames nobody yet"
status: todo
priority: p1
size: m
depends: 0626, 0627, 0628, 0703
branch:
---

## Why

Task 0405: a Mac or Windows host gives fewer signals than Linux. A missing signal must read as "unknown", never as "good".
The owner accepted the spec `docs/design/platform-signals.md` on 2026-12-22 (option a for D1 to D5). This is item 7 of its section 8.
Owner 2026-12-23: collection on a Mac must not wait for the analysis (0629 to 0631). So this task has a strict guard in place of the fine rules.
Task 0754 replaces the guard. This changes the order of section 8 of the spec: item 7 comes before items 4 to 6.

## Done when

- [ ] `readable(2)`, the set of each OS and the writer are built as item 7 of the spec says. A frozen compat file has `v` 2.
- [ ] The guard, one rule in one place: in a session with a missing signal, no incident is blamed on the network and none clears this computer. The result is `inconclusive`, `low`. Observer Trust is never `clean`. The canary is `Unknown`, never `Healthy`.
- [ ] `compare`: a limited session starts no shared fault, joins none, and is never "unaffected" or "best". Its numbers stay visible.
- [ ] The support pack does not say that the observer is excluded, and asks the provider for nothing because of such a session.
- [ ] One sentence says why: this computer does not give all signals. English and natural Ukrainian.
- [ ] Rows, each red without the guard: a Mac session with a 60 s outage; Linux and Mac fail together; only the Mac fails; a permission lost in the session.
- [ ] A Linux session gives the same result as before, and an old session too. No golden file changes.
- [ ] Section 8 of the spec and `docs/CONTRACTS.md` name the new order and the guard.

## How to check

The rows above; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
