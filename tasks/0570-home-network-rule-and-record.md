---
id: 0570
title: Home network: rule, record and observation
status: doing
priority: p1
size: l
depends: 0569
branch: t3/task-0570
---

## Why

The service must know if a path is the home network. Spec: §6, §8 items 2 and 4. No UI and no API here.

## Done when

- [ ] A pure function gives the state of a path for each row H1-H8, and of a request for the four request rules. A Bearer host request is rule 1. The security is that of the joined BSSID; `Open`, `OWE` and `WEP` are `away`.
- [ ] A second pure function decides E1-E5 of "Full access for everyone" from facts that it gets; the interface of the route back to the peer is one of them (E5). Each unknown fact gives "no". Nothing calls it before 0576.
- [ ] The record has `everyone_for`; absent or for another owner token = off. An `on` or a new router clears it.
- [ ] The table D1-D15 of §6 is a table test of that function, one test row for each row and local address.
- [ ] `web-home.toml` is 0600 and atomic. A bad file means `off`, one warning and a `check` WARN.
- [ ] `security_loop` writes all facts of the table "Observation" (§6) to `Live` in one pass, not to the serialised snapshot: also the gateway IP, the BSSID and, for every interface, its name with each IPv4 address and prefix (virtual and tether too, from `getifaddrs`, not from `list_candidates`). The read time is from `CLOCK_BOOTTIME`, not from the wall clock. The field "everyone is on" exists and is false; the password fact is "not known" until 0576.
- [ ] The scan reader calls an encrypted network without a password `OWE`, not `WPA2`, and gives a separate answer "password: yes, no, not known". "Yes" needs every AKM of the RSN and WPA elements to be PSK or SAE; the label of a mixed list does not change. No golden file changes.
- [ ] The support pack test covers `web-home.toml`. No log line holds the SSID or the MAC.

## How to check

Rejects: a path with an unknown gateway MAC and the same gateway IP and subnet is `home`, or a request with peer = local LAN address and a `full` key is `home`, or E1-E5 say "yes" for a Wi-Fi path with unknown security, for the router address, for an own address of the host that is not the local address, or on the cable while a Wi-Fi path in the same subnet is not home or fails E3.

Table tests: H1-H8; E1-E5, each false alone; AKM lists: PSK, SAE, PSK + SAE, OWE, OWE + PSK, OWE + SAE, 802.1X, unknown, empty, cut; WPA1 vendor element: PSK, 802.1X, cut; request rows for cable, Wi-Fi, VPN, bridge, proxy to loopback, proxy to the LAN address, one own address to the other, Bearer over loopback, IPv6, IPv4-mapped. For the scan and `Live` part also `scripts/verify-changed.sh`.

Model: Opus (privacy, access rule).
