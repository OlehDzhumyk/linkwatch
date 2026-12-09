---
id: 0458
title: Readiness rule for check item wifi_not_connected (advisor and the Do this first card)
status: done
priority: p2
size: xs
depends: 0434
branch: t3/w64-0458-0460
---

## Why

0434 added the check item `wifi_not_connected` (WARN line with the nmcli step), but the readiness advisor and the first-run card "Do this first" ignore it: it needs one `Rule` in `crates/lw-config/src/config/risks.rs` (0434 Follow-ups). Kind: behaviour change (advisor text). Model: Sonnet.

## Done when

- [x] One `Rule` for `wifi_not_connected` in `crates/lw-config/src/config/risks.rs` (EN; placeholders only, no Wi-Fi password). No UK text was added: no readiness item has per-code UK text anywhere (the card shows the server's English `spoils`, `evidence` and `fix`; `locale_uk.ts` holds only the card chrome), so a key would have no reader. See Follow-ups.
- [x] A test: a check result with `wifi_not_connected` gives the advice in the readiness assessment and the card's top action.
- [x] Also review 0434 f7: say in the task result if `usb0` / `wwan0` (phone tethering) should be filtered from auto mode; do not change the filter without the owner.

## How to check

Full CI on the CI host.

## Result

- The rule is non-blocking and sits before `iface_missing` (same family, "that path"). A blocker found with it stays on top (test in `readiness.rs`); `[advisor] accept` silences it.
- Review 0434 f7 (`usb0` / `wwan0`): yes for `usb[0-9]` and `rndis*` (phone USB tethering joins a hot-added path on another network). Not for `wwan*` (a real modem, maybe a wanted LTE path; the `target_network` rule already flags a second network). Not changed: the owner decides (`crates/lw-sense/src/link.rs:112`, `is_virtual_name`).

## Follow-ups

- UK text for readiness items (`spoils`, `evidence`, `fix`) does not exist. Decide with the UI chain (0435): a code-keyed table in `locale_uk.ts`, or leave the card in English.
- `docs/ADVISOR.md` table and the code list in `examples/linkwatch.toml` (line 190) lack `wifi_not_connected`: both files are outside this task's list.
- The 0434 f7 filter decision above.
