---
id: 0515
title: Web UI shows a merged list of neighbour networks from the last scans, not one scan
status: done
priority: p3
size: s
depends:
branch: t3/task-0515-merged-scan
---

## Why

Owner, 2026-12-11, lab host in the second home network: a laptop at the same place lists 14
networks; the linkwatch UI lists 6. The UI shows only the last scan (profile `standard`: one scan
each 900 s). One scan misses weak networks (-85 to -90 dBm) and most 5 GHz networks; a root
`iw scan` at the same time found 11. The owner reads the short list as "linkwatch sees less".
Target: after 1.0.

## Done when

- [x] The neighbour list and the spectrum show each BSS seen in the last N scans (N and the age limit are named constants with a reason), with the age of its last sighting.
- [x] A BSS not seen in the last scan is marked (for example dimmed), so the list does not claim it is there now.
- [x] No change to scan frequency (scans add off-channel time and RTT spikes).

## How to check

A UI test with three scans that each miss a different BSS: the list shows the union and marks the
missing ones; with the old code it shows only the last scan.

## Follow-ups

- Done by the coordinator (7bb7bb33): the 4 `testdata/compat/api-fields.txt` lines; full CI green on 7bb7bb33 (bindings and compiled UI gates passed).
- Review r1 f2, f3 (should) -> cleanup batch C1: a guest-view test with BSS from older scans (SSID/BSSID cleared in every row); a UI test that a missing-now BSS is muted and not counted.
- Review r1 f5 (nit): the age uses the record time, not `ScanBss.seen_ms_ago` (same as base).
