---
id: 0308
title: "1.0 C3: the session format has a version, one written rule, and a frozen v0.13.0 fixture"
status: todo
priority: p1
size: m
depends: 0237
branch:
---

## Why

docs/RELEASE-1.0.md C3. A 1.0 user upgrades with a session on disk. Today the session has no
format version and no written rule for change. The reader has no `deny_unknown_fields`, so an
older binary reads newer lines, but nothing tests a session written by v0.13.0, or a session
resumed across an upgrade (lines of both versions in one session).

## Done when

- [ ] `meta.json` (or the first line) carries a format version; the rule "change by adding only"
      is written in docs/CONTRACTS.md with the version policy.
- [ ] A frozen session written by the v0.13.0 binary is in `testdata/golden/frozen-v0.13.0/`
      (synthetic content, no private data) with a pinned `expect.json`.
- [ ] A session with lines of v0.13.0 and of the current version loads with a pinned `expect.json`.
- [ ] Each test fails when a field is renamed in `lw-model` (checked by a mutation, written in the Result).

## How to check

`TARGET_VOLUME=lw-target-0308 sh scripts/verify-changed.sh`, then full CI.
