---
id: 0860
title: "The age limit of the daily summaries works: `daily_max_age_days` is read"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

The config key `daily_max_age_days` is in the example config, and ADR 0013 says that older daily summaries are deleted. No code reads the key. A person who sets it keeps the data and does not know it. Found in 0601 (f14) and again in the review of 0856 (f4).

## Done when

- [ ] A daily summary older than the limit is deleted, with its read marks, by the same path as the other retention. 0 keeps all, as today.
- [ ] Nothing newer than the limit, and no file of another kind, is deleted. A test has a clock that went back, a file with a strange name, and a limit of 1 day.
- [ ] The index and the web statistics show a deleted day as "not measured", as `docs/design/canary-mark-and-stats.md` says.
- [ ] `check` and the documents name what is deleted; `docs/STORE.md` section 5 is right.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". This deletes data of the person: the brief needs a review with this question.
