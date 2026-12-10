---
id: 0377
title: "The web UI prints a signal from the API text, not its own dBm rule"
status: done
priority: p2
size: s
depends: 0361
branch: t3/w85-batch2
---

## Why

Review w8-ui Opus r1 f1 (2026-12-07): `src/web/ui/src/status.ts` `printedDbm` copies
`lw_core::verdict::printed_dbm`. Stack w8-ui round 2 makes the copy round a tie like Rust (to even),
but it stays a second copy of one rule. The clean fix sends the printed text from Rust
(`signal_med_text` next to `signal_med` in `ReportIface`, `SessionRow`, `SupportPointRow`), which
changes the report and API JSON: owner yes first.

## Done when

- [x] Owner decision: add the text fields (format addition) or keep the UI copy with a parity test.
- [x] If fields: not chosen (decision: keep the UI copy), so nothing to do. (Was: the UI shows them and `printedDbm` is deleted; ts-rs bindings; golden entries explained.)
- [x] If the copy stays: one parity test runs both rules on the same values (-74.5, -72.5, -74.6, -75.0).

## How to check

`ak check fast`; `npm run check && npm run build`; full CI; local golden check.

## Decisions

- Coordinator, 2026-12-10 (owner may revert): keep the UI copy and add a parity test (no format
  change). The text-field item is not done.

## Result

- One table `src/web/ui/test/dbm-parity.json` (-74.5, -72.5, -74.6, -75.0, -75.5, -74.75, -74.96
  and the weak limit -75). `printed_dbm_gives_the_strings_of_the_shared_parity_table`
  (crates/lw-core/src/verdict/dbm.rs) and `checkPrintedDbmParity` (src/web/ui/test/views.mjs)
  check it. Before, the UI test held its own copy of the Rust strings.
- RED with throwaway changes (not committed): UI half away from zero -> -74.5 and -72.5 fail; Rust
  `.round()` -> the Rust test fails.
