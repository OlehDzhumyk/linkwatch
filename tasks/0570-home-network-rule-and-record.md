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
- [ ] A second pure function decides E1-E5 of "Full access for everyone" from facts that it gets. Each unknown fact gives "no". Nothing calls it before 0576.
- [ ] The record has `everyone_for`; absent or for another owner token = off. An `on` or a new router clears it.
- [ ] `web-home.toml` is 0600 and atomic. A bad file means `off`, one warning and a `check` WARN.
- [ ] `security_loop` writes gateway MAC, subnet, SSID, own address and read time of each path to `Live`, not to the serialised snapshot.
- [ ] The scan reader calls an encrypted network without a password `OWE`, not `WPA2`, and can tell an RSN element without an AKM that it knows. No golden file changes.
- [ ] The support pack test covers `web-home.toml`. No log line holds the SSID or the MAC.

## How to check

Rejects: a path with an unknown gateway MAC and the same gateway IP and subnet is `home`, or a request with peer = local LAN address and a `full` key is `home`, or E1-E5 say "yes" for a Wi-Fi path with unknown security, for the router address or for a second interface with the same subnet that is not home.

Table tests: H1-H8; E1-E5, each false alone; request rows for cable, Wi-Fi, VPN, bridge, proxy to loopback, proxy to the LAN address, Bearer over loopback, IPv6. For the scan and `Live` part also `scripts/verify-changed.sh`.

Model: Opus (privacy, access rule).
