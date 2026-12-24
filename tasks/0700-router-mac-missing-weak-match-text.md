---
id: 0700
title: "Router MAC is missing: no \"confirmed\" for a weak match, and a group MAC of the gateway is a security fact"
status: todo
priority: p1
size: s
depends: 0648
branch:
---

## Why

Findings f1 to f5 of `reviews/2026-12-22-0648-claude-opus-5-6-r1.md`. They must be closed before the macOS router and Wi-Fi readers give data.

## Done when

- [ ] f1: `compare` says "confirmed" only when each pair is `Same`. Else it says that the network is probably the same and that the router MAC is not known, with the reason of the weakest pair. A test has two sessions with one real MAC and a third with the placeholder.
- [ ] f2: an ARP reply that gives a group MAC for the gateway is a security fact of its own. It never becomes the identity of the router. The report says if the Linux kernel accepts such a reply, with the source.
- [ ] f3: the comment of `mac_hidden` says that its result depends on the `meta.json` of today, and what follows from it.
- [ ] f4: the BSSID comparisons in `scan_merge.rs`, `reset_watch.rs` and `wifi/station.rs` do not treat two missing values as one access point.
- [ ] f5: when the platform hides the router MAC, the home setup names the missing permission and does not say "try again".

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying"; private sessions, because a comparison text changes.
