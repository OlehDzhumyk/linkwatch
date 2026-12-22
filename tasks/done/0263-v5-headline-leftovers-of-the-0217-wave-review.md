---
id: 0263
title: V5: headline leftovers of the 0217 wave review
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

Left by task 0217 and its two review rounds (2026-12-05).
1. Router resets do not replace `all_ok_observer` and `all_ok_load`.
2. A live security event does not reload the report headline.
3. The -75 dBm limit is a constant in two places.
4. The `router_resets` argument `n` is not used.
5. Readiness and asks say "DHCP server" for a gateway-only change.
6. The header pill says "All OK" above an amber evidence hero.
7. Tests: one assertion compares `headline_text` with itself; the three new UK texts have no drift test.
8. `tools/size-baseline.json` still allows the old size of `build_pack`.

## Done when

- [ ] Each item is fixed with a test, or the task says why it stays.
- [ ] Owned files: crates/lw-core/src/**, crates/lw-support-report/src/**, src/web/ui/**, tools/size-baseline.json, CHANGELOG.md

## How to check

Full CI passes.

## Dropped

Items 3, 4 and 8 are gone (WEAK_SIGNAL_DBM only in crates/lw-model/src/limits.rs:42; no router_resets function; no build_pack row in tools/size-baseline.json). Items 1, 2, 5, 6 and 7 moved to task 0516 (C1).
