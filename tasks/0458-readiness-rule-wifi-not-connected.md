---
id: 0458
title: Readiness rule for check item wifi_not_connected (advisor and the Do this first card)
status: todo
priority: p2
size: xs
depends: 0434
branch:
---

## Why

0434 added the check item `wifi_not_connected` (WARN line with the nmcli step), but the readiness advisor and the first-run card "Do this first" ignore it: it needs one `Rule` in `crates/lw-config/src/config/risks.rs` (0434 Follow-ups). Kind: behaviour change (advisor text). Model: Sonnet.

## Done when

- [ ] One `Rule` for `wifi_not_connected` in `crates/lw-config/src/config/risks.rs`, with EN and natural UK text (placeholders only, no Wi-Fi password).
- [ ] A test: a check result with `wifi_not_connected` gives the advice in the readiness assessment and the card's top action.
- [ ] Also review 0434 f7: say in the task result if `usb0` / `wwan0` (phone tethering) should be filtered from auto mode; do not change the filter without the owner.

## How to check

Full CI on the CI host.
