---
id: 0864
title: "Each stored value has a row in one catalogue, and a test finds a missing row"
status: done
priority: p1
size: m
depends:
branch: t3/task-0864
---

## Why

Owner 2026-12-26 ([docs/design/analysis-concept.md](../docs/design/analysis-concept.md), P7 and P8, table T1 in section 4.2). The stored data has at least 8 forms of "not read". The row costs little when a collector lands; later a person must read each collector again.

## Done when

- [x] A `const` table in Rust. Columns: record and field; kind (counter, level, event, probe); unit; base; scope; period; hold time of a level; form of "not read"; reader; platforms; whether the time is of the event or of its read; first reader, or "collected only".
- [x] All fields of `testdata/compat/session-fields.txt` have a row. A new field with no row fails a test that names the field.
- [x] `docs/design/collection-inventory.md` stays the plan; the table is the state. Nothing is written in both by hand.
- [x] AGENTS.md "Hit every surface" has one line for it.
- [x] No stored data and no result changes.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: new `crates/lw-model/src/catalogue/**`, `crates/lw-model/src/lib.rs`, `AGENTS.md`, `docs/CONTRACTS.md`, `tasks/0864-*.md`

## Follow-ups

- A 0 or `false` that means "not read" is written today for `sample.rx_delta`, `sample.tx_delta` and the link facts of Linux (`NotRead::ZeroWritten`). A reader cannot tell it from a real 0. A change needs a decision on the format.
- No code writes the event `signals` or `meta.signals` today, so their rows say "no code writes it".
- The rows with `NotKnown` need a source: the start of the Wi-Fi totals `tx_retries`, `tx_failed`, `beacon_loss`, `rx_drop_misc`, `fcs_errors`, of the survey times and of the router totals.
- A failed read of `counters.host.power_supplies[].online` or `status` looks like a supply that has none: `counters.not_seen` does not name it. `event.public_addr.iface` and `counters.host.rfkill[].kind` write an empty text for "not known" (`NotRead::Placeholder`).
