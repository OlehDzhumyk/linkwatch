---
id: 0258
title: ak adoption 2: ratchet.test_files merges the paired ratchet rules; privacy allow lines
status: done
priority: p2
size: xs
depends:
branch: t3/ak-test-files
---

## Why

agent-kit added `ratchet.test_files` (its task 0142) and allow lines in the patterns file (its task
0141) after the linkwatch feedback of 0257. Follow-up of 0257.

## Done when

- [x] `.agent-kit.toml`: one `test_files` list; `test-sleep` and `test-wall-clock` are one rule each
  with `scope = "test"`; the `.inline` rules are gone. Totals unchanged (9, 35, 0).
- [x] The patterns file (local, untracked) uses allow lines for the placeholders in place of
  character classes; the generic patterns cover the name only. Not part of the commit.

## How to check

`ak ratchet check` passes; `ak ratchet diff --base master` lists only the merge of the rules.

Files you own: `.agent-kit.toml`, `ratchet-baseline.toml`, `tasks/done/0258-*`.

