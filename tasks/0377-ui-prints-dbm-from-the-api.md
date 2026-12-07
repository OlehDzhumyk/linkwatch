---
id: 0377
title: "The web UI prints a signal from the API text, not its own dBm rule"
status: todo
priority: p2
size: s
depends: 0361
branch:
---

## Why

Review w8-ui Opus r1 f1 (2026-12-07): `src/web/ui/src/status.ts` `printedDbm` copies
`lw_core::verdict::printed_dbm`. Stack w8-ui round 2 makes the copy round a tie like Rust (to even),
but it stays a second copy of one rule. The clean fix sends the printed text from Rust
(`signal_med_text` next to `signal_med` in `ReportIface`, `SessionRow`, `SupportPointRow`), which
changes the report and API JSON: owner yes first.

## Done when

- [ ] Owner decision: add the text fields (format addition) or keep the UI copy with a parity test.
- [ ] If fields: the UI shows them and `printedDbm` is deleted; ts-rs bindings; golden entries explained.
- [ ] If the copy stays: one parity test runs both rules on the same values (-74.5, -72.5, -74.6, -75.0).

## How to check

`ak check fast`; `npm run check && npm run build`; full CI; local golden check.
