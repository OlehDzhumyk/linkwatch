---
id: 0704
title: "Busy channel: the pack names the count of the other times, one limit for the live advisor, a level for each access point"
status: todo
priority: p3
size: m
depends: 0636
branch:
---

## Why

Finding f8 of `reviews/2026-12-22-0636-claude-opus-5-6-r1.md` and the follow-ups of the worker of task 0636. Analysis is not a priority now (owner, 2026-12-22).

## Done when

- [ ] f8: the support pack says how many more busy times the session had (`f_busy_raised_more`), in English and Ukrainian.
- [ ] `tools/check-thresholds.py` reads `crates/lw-core/src/analyze/busy/limits.rs`.
- [ ] The live advisor (`lw-router/src/advice.rs`, limit 60 %) uses the usual level, or a comment says why it cannot.
- [ ] A new access point or place on the same frequency does not mix two usual levels, or the report names this limit.
- [ ] A note in ADR 0010 or a task: a router answer in a busy time is weaker evidence (numbers in ADR 0025).

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying" and the private sessions. A golden change only where the text of the pack changes.
