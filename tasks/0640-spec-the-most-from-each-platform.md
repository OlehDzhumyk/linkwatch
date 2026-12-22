---
id: 0640
title: "Spec: take the most from each platform, not only what all platforms share"
status: done
priority: p2
size: m
depends:
branch: t3/task-0640
---

## Why

Owner 2026-12-22: "It would also be worth it to get the maximum from each platform."
`docs/design/platform-signals.md` says which signals of Linux a Mac or Windows host lacks. Many cells say "not known", and
nobody listed the sources that only one platform has. A platform must not be limited to the common part.

## Done when

- [x] `docs/design/platform-maximum.md` has one table for each of Linux, macOS and Windows: each useful native source, what it proves, permission, load, privacy, and if it was run, only read in documentation, or not checked.
- [x] Each "not known" cell of `platform-signals.md` section 2 has an answer with a source, or a named test that will answer it.
- [x] Linux: what a Raspberry Pi, a PC and a laptop with common Wi-Fi and Ethernet drivers can give that we do not read.
- [x] macOS: small read-only programs ran on the development Mac for the most important sources. The result has no private value.
- [x] Each platform has its best plan: which sources tasks 0407 and 0408 must read first, which need a signed app or administrator rights, and what stays impossible.
- [x] A list of small tasks in order of value, and at most 5 owner decisions with a recommended option.

## How to check

Review of the document against the sources. No product code in this task.
