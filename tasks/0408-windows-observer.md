---
id: 0408
title: After 1.0: Windows minimal observer (IP Helper, IcmpSendEcho2Ex, WlanAPI, service)
status: dropped
priority: p3
size: l
depends: 0404, 0405, 0680, 0681
branch:
---

Note: remove the Windows `run` refusal of task 0590.

Waits (owner 2026-12-22): Windows maybe later, not now.

Parts: 0680 and 0681 have the work. This task closes with them.

## Why

Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. Sources: IP Helper API (GetAdaptersAddresses, NotifyIpInterfaceChange), IcmpSendEcho2Ex with a source address, DNS and TCP bound to the interface address, WlanAPI for RSSI, channel, SSID (location permission on Windows 11). Runs as a Windows service. No subprocesses. Needs a Windows test machine.

## Done when

- [ ] A session recorded on Windows loads in `analyze` and `compare` on Linux.
- [ ] The capability set (0405) marks the missing signals.
- [ ] The own IPv6 prefixes reach the alert redaction before the first push; the token file has access protection, or there is no web token; the boot clock is real before the sync check can be true (`docs/design/platform-seam.md`, section 9).
- [ ] Owned files: 

## How to check

Full CI; for 0407-0411 also a run on the real platform.

## Dropped

Merged into 0680 and 0681 (owner 2026-12-23).
