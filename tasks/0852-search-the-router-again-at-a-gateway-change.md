---
id: 0852
title: "Search the router again when the gateway changes"
status: todo
priority: p2
size: s
depends: 0687
branch:
---

## Why

Review of 0687, round 1. The UPnP reader keeps its router until three polls fail. When the gateway changes and the old router still answers, for example an outer router on cable while the home moves to Wi-Fi, the counters and facts stay those of the old router. Task 0687 ties each value to the router that answered, so no value is false. But the router of the current path is not read.

The rest of 0687 is here too: the values were read from one test router only.

## Done when

- [ ] A new gateway of a path starts one new search, with a limit for a path that changes often. The poll of the counters stays on time.
- [ ] The counters do not mix two routers: the reset mark is set at the change, and `reader_state` stays right.
- [ ] `router.upnp_url` wins: no search.
- [ ] Rest of 0687: the bytes of one real hour are measured. The time of `GetFirewallStatus` and of a real rule list is measured, or `docs/LIMITS.md` says that it is not. One run inside the systemd unit.

## How to check

A test with two routers on loopback: the gateway changes, the old router still answers, and the next record is of the new one. It is red before the change. A measurement on a real host needs the yes of the owner.
