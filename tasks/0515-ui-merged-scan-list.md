---
id: 0515
title: Web UI shows a merged list of neighbour networks from the last scans, not one scan
status: doing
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

- [ ] Add 4 lines to `testdata/compat/api-fields.txt` (file not owned by 0515): `ScanEntry.sightings`, `Sighting`, `Sighting.age_s`, `Sighting.in_last` (sorted in place). Test `api::compat_tests::api_fields_change_only_by_adding` fails without them; all other tests passed on the CI host (1905 of 1906).
