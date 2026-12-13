---
id: 0517
title: "J1: journey audit from a clean install to daily canary use (design, no code)"
status: todo
priority: p2
size: m
depends:
branch: t3/task-0517-journey-audit
---

## Why

Owner priority 2 (2026-12-08): the person journey from download to daily "internet canary" use.
Plan after 1.0 (`.git/handover/plan-after-1.0.md`, W1 row J1). Task 0514 showed that a first
check after a clean install gave a false NO-GO; more such gaps are likely. Model: Opus.

## Done when

- [ ] A step table from the GitHub .deb to a week of use: install, first check, start, web sign-in and pairing, guest view, ntfy alert, mark, daily/week/month statistics, support pack, upgrade, remove/purge. One row per step: what the person does, what they see (quoted text), what is wrong or missing, severity.
- [ ] Evidence by running the real 1.0 .deb in a disposable container or VM on a CI host (not the lab host), or by reading the code and docs where a run is not possible (say which).
- [ ] Each gap becomes a task file (todo, with a Rejects-style check) or a box in an existing task.

## How to check

The audit file `.git/handover/journey-audit.md` exists; every gap row links a task id.
