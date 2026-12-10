---
id: 0498
title: "Surfaces: one DHCP rule in the pack; no rogue_gateway event from a normal network change; repeater is not ARP spoofing"
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Release arch review part C (.git/handover/arch-review-C.md): a cable moved to another router gives an urgent rogue-gateway push and a pack that says rogue DHCP and do not file an ISP ticket (f1, f2); a Wi-Fi repeater gives a high ARP-spoofing push (f4).
Kind: release fix (arch review 2026-12-10). Model: Opus.

## Done when

- [ ] f1: the pack uses `Evidence::dhcp_server_changed`; `is_gateway_or_dhcp_change` is deleted. Test asserts readiness warnings and asks: a line outage plus a gateway change gives no `RogueDhcp` and no `local_rogue_dhcp` ask.
- [ ] f2: the gateway/DHCP detector reports a change only when the target watch says `Same` for that read. fs test: a network change gives one `network_change` event and no `rogue_gateway` event.
- [ ] f4: one gateway IP with two MACs on two different paths is severity medium, with words that a repeater can cause it; the same path stays high.

## How to check

Rows fail on master; `FULL=1 ak ci remote` GREEN; golden files unchanged or each entry explained.
