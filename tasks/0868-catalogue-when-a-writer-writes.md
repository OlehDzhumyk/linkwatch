---
id: 0868
title: "The signal catalogue says when each writer writes, and what it writes after a failure"
status: done
priority: p1
size: s
depends:
branch: t3/task-0868
---

## Why

0864 had two review rounds; two causes of false rows stayed (`reviews/2026-12-26-0864-claude-opus-5-6-r2.md`, f1 and f2). Another round of the same check is not permitted, so this task has another approach: start from each writer, not from each row. It continues the branch `t3/task-0864` (head 02f1584e), which is not merged. The merge of this task closes 0864 too.

## Done when

- [x] A list of each place that writes an event, with the exact fields that it compares before it writes. A field that is not compared is never `Level(NextChange)`. f1 (8 rows) and f3 are correct.
- [x] Each row with a number or a `bool` and `Never`: what does the writer store after a failed read? f2 is correct; `ZeroWritten` where a failure writes 0.
- [x] f4 and f5 of the review.
- [x] The doc comment of `Hold::NextChange` states the rule, so that the author of a new row reads it.
- [x] No stored data and no result changes.

## How to check

The tests of the catalogue; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: `crates/lw-model/src/catalogue/**`, `crates/lw-model/src/catalogue.rs`, `tasks/0868-*.md`, `tasks/0864-*.md`

## Follow-ups

- A failed read of `lan.ping_alive`, `survey.entries[].in_use`, `sample.link.present` and `event.retention.age_backlog_days` stores 0 or `false`, so a reader cannot tell it from a real one. A change needs a decision on the format, as in 0864.
- No test can prove that a writer compares a field: the rule is in the doc comment of `Hold::NextChange` only.
