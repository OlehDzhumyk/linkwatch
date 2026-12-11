---
id: 0457
title: A hot-added path gets target watch, Wi-Fi poll, rtnl, counters, lease and sentinels (review 0434 f1, f2)
status: done
priority: p1
size: m
depends: 0434
branch: t3/w62-0457
---

## Why

Review 0434 r1 (reviews/2026-12-09-0434-claude-opus-5-5-r1.md) f1, f2. After 0434, a path added at run time is probed by the tick, but the start-time copies of the interface list do not know it: target watch (`crates/lw-run/src/target_watch.rs:45` returns None, so no `network_change` and no session split; targets and fingerprint in meta stay empty), Wi-Fi poll, scan and events (no station and power-save data, so no masking evidence for that path), rtnl, counters, lease, sentinels. In auto mode a new session can start days later. Kind: behaviour change (collector). Model: Opus. Choose one design and say why: (a) a hot add splits the session the way `network_change` does (new session starts all tasks with the full list), or (b) each task reads `IfaceList`. The split must not look like a restart with a gap to the analysis.

## Design

Choice: (b) each task reads `IfaceList` (the live path list); no session split on a hot add.

Reason:
- A split cuts the session at the add. An outage that is open at that moment becomes two
  episodes in two sessions, and a multi-day Ethernet session breaks in two because of a USB
  adapter. The start rule can also continue the old session id, so the cut looks like a restart
  with a gap. (b) has no new session boundary, so the analysis sees one continuous session.
- The tick, `security_loop` (gateway, fingerprint), lease, observer, lan and the Wi-Fi event
  map already read the live list. Only these tasks hold a start-time copy: target watch, Wi-Fi
  poll and scan (and their spawn rule), rtnl, counters, uevent sentinels.
- How each one adopts a new path: target watch adds the path at its first read (that read is its
  target, a fill, never a change) and gives the targets to `meta.json`; Wi-Fi poll and scan read
  the list every round and open nl80211 when the first Wi-Fi path is there (auto mode starts
  them with no Wi-Fi path, they wait); rtnl and uevent listeners open again with the new list;
  counters make a new collector (its first read after the add has no changes, as at start).
- The session fingerprint: `security_loop` already fills it from the live list
  (`network_info` events); the session loader merges them into `meta.network` (lw-session acc.rs).

## Done when

- [x] A test: zero paths at start, `eth1` appears, then `eth1` joins another network: a `network_change` (or the split of design a) is written and meta has targets and fingerprint.
- [x] A test: a hot-added Wi-Fi path gets station and power-save samples within one poll period.
- [x] Review 0434 f3 (headline share counts hours with zero paths as not seen) is written as a Follow-up only (analyzer frozen).
- [x] No new Verdict, cause or Attribution; golden diff empty or each entry explained.

## How to check

Full CI on the CI host; local golden check (coordinator).

## Follow-ups

- Review 0434 f3 (analyzer frozen): `crates/lw-core/src/verdict/nothing_measured.rs:12` takes the
  measured share from the most seen ticks of one path. Hours with zero paths (the WAITING note) are
  seen by no path, so 2 h waiting + 10 min measured gives a share near 100 % and the headline can
  speak for the whole session span. Count the waiting time as not measured.
- The counters of a hot-added path: the new collector after an add has no changes in its first
  read (all paths, about 10 s of host and link counter changes, and one CPU throttle and PCIe
  baseline). A collector that can add an interface (lw-sense `Collector`, `Sentinels`) removes it.
