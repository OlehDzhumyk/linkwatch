---
id: 0472
title: Investigate the lab 13:12 outage blamed on the observer (owner 2026-12-09)
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Owner questionnaire 2026-12-09: on the lab, the 13:12 Wi-Fi outage (session 20261208T112858Z) was blamed on the observer, at -61 dBm and 60% busy channel. Owner choice: investigate with the recorded data. Change a rule before 1.0 only if a defect is proven (analyzer frozen).

## Done when

- [ ] Read-only investigation (Opus): which signals made the observer attribution; whether they were true host faults or Wi-Fi/radio effects; quote only aggregates (no raw lines, no SSID, no LAN address).
- [ ] Verdict: defect proven (with the failing input and the rule file:line) or attribution correct.
- [ ] If a defect: a fix task with a red test spec; else a note in this file.
- [ ] Owned files: (coordinator sets them in the brief)

## How to check

The result is written in this file; no code change in this task.

