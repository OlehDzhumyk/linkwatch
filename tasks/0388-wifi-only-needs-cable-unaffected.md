---
id: 0388
title: Count a Wi-Fi outage as Wi-Fi-only only when the cable session was unaffected at that time (all states)
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Review 0375 r2 Opus f1 (should CONFIRMED, traced): `crates/lw-core/src/pack_rules/wifi_only.rs:43` counts a
Wi-Fi outage when a same-network cable was measured at that time, not when the cable stayed up (ADR 0010
rule 4 says "stayed up"). Input: 3 sessions on one gateway. Cable A and Wi-Fi B both have an unproven
one-path wan_down at 1h; C stays up, so the 1h cluster is not SharedOutage. A has a short wan_down alone
at 3h (LocalOnly gives wifi_only_corr). Result: wifi_only_fault and "do NOT file an ISP ticket", but the
cable failed at 1h. The same gap exists for LanDown since 0298.

Kind: behaviour change (support pack). Model: Opus.

## Done when

- [ ] A Wi-Fi episode counts only when the cable session was unaffected at that time (e.g. `CompareReport.unaffected`), for every state.
- [ ] A row with the 3-session input above gives no Wi-Fi-only fault; fails on the old code.
- [ ] Golden diff explained per entry.

## How to check

Full CI on the CI host; `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`.
