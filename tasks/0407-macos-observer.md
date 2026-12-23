---
id: 0407
title: After 1.0: macOS minimal observer (link, ICMP, DNS, TCP, CoreWLAN Wi-Fi, launchd)
status: dropped
priority: p3
size: l
depends: 0404, 0405, 0678, 0679
branch:
---

Note: remove the macOS `run` refusal of task 0590. Also: `cargo test -p lw-sense` passes on macOS (50 reader tests use fake sysfs or /run trees: gate them to Linux or use a real reader); `host_name` and `/etc/resolv.conf` on macOS; `is_root` reads /proc on macOS.

Parts: 0678 and 0679 have the work. This task closes with them.

## Why

Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. Sources: getifaddrs and the routing socket (PF_ROUTE) for link state; unprivileged ICMP (SOCK_DGRAM) with IP_BOUND_IF; DNS and TCP bound to the interface; CoreWLAN for RSSI, channel, SSID (SSID and BSSID need the location permission, so a signed app). Runs under launchd. No subprocesses.

## Done when

- [ ] A session recorded on a Mac loads in `analyze` and `compare` on Linux.
- [ ] The capability set (0405) marks the missing signals.
- [ ] The own IPv6 prefixes reach the alert redaction before the first push (`docs/design/platform-seam.md`, section 9).
- [ ] Owned files: 

## How to check

Full CI; for 0407-0411 also a run on the real platform.


- [ ] Clippy `-D warnings` on macOS and Windows: `crates/lw-run/src/background.rs:90` `drop(nl)` gives `clippy::drop_non_drop` (found by task 0594, 2026-12-22).

## Dropped

Merged into 0678 and 0679 (owner 2026-12-23).
