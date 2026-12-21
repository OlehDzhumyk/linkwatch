---
id: 0549
title: Support pack says unknown NTP state, not "not synchronised"
status: dropped
priority: p2
size: s
depends: 0544
branch:
---

## Why

Review 0544 r2 f1. The support pack treats an unknown clock (`clock_synced: None`) as "not synchronised" (`crates/lw-support-report/src/facts.rs:187`). After 0544 more old sessions reach this rule. The warning "Host clock was not NTP-synchronised" is then a claim that the data does not hold.

## Done when

- [ ] The pack has a third state "NTP state unknown", with EN and UK text in `crates/lw-support-report/src/i18n.rs`. `None` gives no warning that the clock was unsynchronised.
- [ ] Test rows: `Some(true)`, `Some(false)`, `None`.
- [ ] Golden `pack-hashes.txt` changes are explained entry by entry. No `expect*.json` or `snapshot*.json` change without a reason.
- [ ] Also pin the row "MAC equal, public address differs gives network (0,1,0)" in `crates/lw-core/src/analyze/tests/host_and_router.rs` (r2 f2). Rename `power_save_unread` in `PackFacts` and `RuleFacts` to the positive `power_save_read` (r2 f4).
- [ ] Owned files: `crates/lw-support-report/src/facts.rs`, `crates/lw-support-report/src/i18n.rs`, `crates/lw-core/src/pack_rules.rs`, `crates/lw-core/src/analyze/tests/host_and_router.rs`, `testdata/golden/**`, `CHANGELOG.md`

## How to check

Full CI on the CI host. Golden: explain each entry.

## Dropped

Merged into 0548 (owner yes, 2026-12-21).
