---
id: 0864
title: "Each stored value has a row in one catalogue, and a test finds a missing row"
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Owner 2026-12-26 ([docs/design/analysis-concept.md](../docs/design/analysis-concept.md), P7 and P8, table T1 in section 4.2). The stored data has at least 8 forms of "not read". The row costs little when a collector lands; later a person must read each collector again.

## Done when

- [ ] A `const` table in Rust. Columns: record and field; kind (counter, level, event, probe); unit; base; scope; period; hold time of a level; form of "not read"; reader; platforms; whether the time is of the event or of its read; first reader, or "collected only".
- [ ] All fields of `testdata/compat/session-fields.txt` have a row. A new field with no row fails a test that names the field.
- [ ] `docs/design/collection-inventory.md` stays the plan; the table is the state. Nothing is written in both by hand.
- [ ] AGENTS.md "Hit every surface" has one line for it.
- [ ] No stored data and no result changes.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: new `crates/lw-model/src/catalogue/**`, `crates/lw-model/src/lib.rs`, `AGENTS.md`, `docs/CONTRACTS.md`, `tasks/0864-*.md`
