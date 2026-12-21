---
id: 0570
title: Home network: rule, record and observation
status: todo
priority: p1
size: m
depends: 0569
branch:
---

## Why

The service must know if a path is the home network. Spec: §6, §8 items 2 and 4. No UI and no API here.

## Done when

- [ ] A pure function gives the state of a path for each row H1-H8, and of a request for the four request rules. A Bearer host request is rule 1. The security is that of the joined BSSID; `Open`, `OWE` and `WEP` are `away`.
- [ ] `web-home.toml` is 0600 and atomic. A bad file means `off`, one warning and a `check` WARN.
- [ ] `security_loop` writes gateway MAC, subnet, SSID, own address and read time of each path to `Live`, not to the serialised snapshot.
- [ ] The scan reader calls an encrypted network without a password `OWE`, not `WPA2`. No golden file changes.
- [ ] The support pack test covers `web-home.toml`. No log line holds the SSID or the MAC.

## How to check

Rejects: a path with an unknown gateway MAC and the same gateway IP and subnet is `home`, or a request with peer = local LAN address and a `full` key is `home`.

Table tests: H1-H8; request rows for cable, Wi-Fi, VPN, bridge, proxy to loopback, proxy to the LAN address, Bearer over loopback, IPv6. For the scan and `Live` part also `scripts/verify-changed.sh`.

Model: Opus (privacy, access rule).
