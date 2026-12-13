---
id: 0518
title: "Guest view: replace a wlx<MAC> interface name in free text with its alias"
status: todo
priority: p2
size: s
depends: 0492
branch: t3/task-0518-guest-alias
---

## Why

Review 0492 r1 f3: the support pack and push alias a `wlx<MAC>` interface name, but the guest
web view still shows it in free text (also after an address zone, `[hidden]%wlx...`). The MAC is
private data. Not new in 0492 (the old guest masker kept it too). Model: Sonnet.

## Done when

- [ ] The guest view replaces every `wlx<MAC>` interface name in free text with the same alias that the pack and push use, through the one masker in lw-model (no second rule).
- [ ] A guest test row with the name in free text and after a zone fails on the code of 0492 and passes with the fix.

## How to check

The guest test row; `ak check fast`; full CI.
