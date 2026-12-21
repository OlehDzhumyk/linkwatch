---
id: 0408
title: After 1.0: Windows minimal observer (IP Helper, IcmpSendEcho2Ex, WlanAPI, service)
status: blocked
priority: p3
size: l
depends: 0404, 0405
branch:
---

## Why

Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. Sources: IP Helper API (GetAdaptersAddresses, NotifyIpInterfaceChange), IcmpSendEcho2Ex with a source address, DNS and TCP bound to the interface address, WlanAPI for RSSI, channel, SSID (location permission on Windows 11). Runs as a Windows service. No subprocesses. Needs a Windows test machine.

## Done when

- [ ] A session recorded on Windows loads in `analyze` and `compare` on Linux.
- [ ] The capability set (0405) marks the missing signals.
- [ ] Owned files: 

## How to check

Full CI; for 0407-0411 also a run on the real platform.

