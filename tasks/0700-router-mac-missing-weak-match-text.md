---
id: 0700
title: "Router MAC is missing: no \"confirmed\" for a weak match, and a group MAC of the gateway is a security fact"
status: done
priority: p1
size: s
depends: 0648
branch: t3/task-0700
---

## Why

Findings f1 to f4 of `reviews/2026-12-22-0648-claude-opus-5-6-r1.md`. They must be closed before the macOS router and Wi-Fi readers give data.

## Done when

- [x] f1: `compare` says "confirmed" only when each pair is `Same`. Else it says that the network is probably the same and that the router MAC is not known, with the reason of the weakest pair. A test has two sessions with one real MAC and a third with the placeholder.
- [x] f2: an ARP reply that gives a group MAC for the gateway is a security fact of its own. It never becomes the identity of the router. The report says if the Linux kernel accepts such a reply, with the source.
- [x] f3: the comment of `mac_hidden` says that its result depends on the `meta.json` of today, and what follows from it.
- [x] f4: the BSSID comparisons in `scan_merge.rs`, `reset_watch.rs` and `wifi/station.rs` do not treat two missing values as one access point.
- f5 (the text of the home setup) moved to task 0854 (coordinator, 2026-12-25).

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying"; private sessions, because a comparison text changes.

## Fact: Linux accepts a group MAC in an ARP reply

Source: Linux v6.12 (v5.10 is the same). In `net/ipv4/arp.c`, `arp_process` gives the sender MAC to `neigh_update` with no check for a group address. `__neigh_update` in `net/core/neighbour.c` stores it, and `arp_format_neigh_entry` prints it in `/proc/net/arp`. A permanent entry does not change. So the detector `gateway_group_mac` can fire.
