---
id: 0532
title: Lenient TX/RX bitrate parse; a bad rate nest loses only its own fields
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Review 0223a r1 f1 (reviews/2026-12-13-0223a-claude-opus-5-5.md). In
`crates/lw-sense/src/wifi/mod.rs` (`parse_station`, the TX_BITRATE and RX_BITRATE arms) a nest with a
bad inner length returns an error with `?`. The poll then loses the whole station: signal,
counters and the 0223a fields. Old code, not a 0223a regression. Only a corrupt message triggers it.
Also from the same review: f2 chain signals are stored by position, not by chain index; f4 the
assert `width_mhz == None` in `rate_info_tests.rs` cannot fail.

## Done when

- [ ] A test with a truncated TX_BITRATE nest fails on master: the station keeps signal and counters; only the rate fields are None.
- [ ] f2: chain values keep the chain index (or a doc comment states position order and why).
- [ ] f4: the assert that cannot fail is removed or replaced.
- [ ] No golden file change.

## How to check

Full CI on the CI host.
