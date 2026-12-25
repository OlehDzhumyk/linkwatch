---
id: 0700
title: "Router MAC is missing: no \"confirmed\" for a weak match, and a group MAC of the gateway is a security fact"
status: blocked
priority: p1
size: s
depends: 0648
branch: t3/task-0700
---

## Why

Findings f1 to f4 of `reviews/2026-12-22-0648-claude-opus-5-6-r1.md`. They must be closed before the macOS router and Wi-Fi readers give data.

## Done when

- [x] f1: `compare` says "confirmed" only when each pair is `Same`. Else it says that the network is probably the same and that the router MAC is not known, with the reason of the weakest pair. A test has two sessions with one real MAC and a third with the placeholder.
- [ ] f2: an ARP reply that gives a group MAC for the gateway is a security fact of its own. It never becomes the identity of the router. The report says if the Linux kernel accepts such a reply, with the source.
- [x] f3: the comment of `mac_hidden` says that its result depends on the `meta.json` of today, and what follows from it.
- [x] f4: the BSSID comparisons in `scan_merge.rs`, `reset_watch.rs` and `wifi/station.rs` do not treat two missing values as one access point.
- f5 (the text of the home setup) moved to task 0854 (coordinator, 2026-12-25).

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying"; private sessions, because a comparison text changes.

## Blocked

f2 is open. The rule "group MAC" must be in `crates/lw-model/src/net.rs` only, and that module is private. The other crates need the export in `crates/lw-model/src/lib.rs`, which the brief does not give to this task.
Linux accepts such a reply: in v6.12 `net/ipv4/arp.c`, `arp_process` gives the sender MAC to `neigh_update` with no check for a group address, and `arp_seq_show` prints the entry. So the detector can fire.
