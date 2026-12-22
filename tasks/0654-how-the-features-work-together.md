---
id: 0654
title: "Design: how the open features work together, tested on whole scenarios before the code"
status: done
priority: p1
size: m
depends: 0639, 0640
branch: t3/task-0654
---

## Why

Owner 2026-12-22: one Opus agent plans how all features interact, with the nuances, and analyses the behaviour before the code.
More than 20 open tasks add signals, tests and conclusions. Each spec is good alone, but two of them can judge the same outage in
different ways (for example: busy channel, host delay, queue of this host, soft driver reset and a missing signal in one second).

## Done when

- [x] `docs/design/feature-interaction.md` has one map: signal, fact, conclusion, sentence. Each conclusion has one owner in the code.
- [x] It gives the order of the evidence when several suspects explain the same outage, against the rules in the code now.
- [x] 12 to 16 whole scenarios have the exact text that a person must read, and which feature gives each part. Each open feature is in one scenario or more.
- [x] Each conflict, double rule, gap or wrong order has a decision or a question, and the task that corrects it.
- [x] The open task files agree with the document (dependencies, limits, owner of a value).
- [x] The order of the work has parallel groups without common files, and says where to stop and measure.
- [x] Each scenario says how it becomes one end-to-end test with synthetic data.
- [x] At most 5 decisions for the owner, each with a recommended option.

## How to check

Review of the document against the code and the specs. No product code in this task.
