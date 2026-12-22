---
id: 0633
title: "check says when the CRC count is not read"
status: done
priority: p2
size: xs
depends:
branch: t3/task-0633
---

## Why

`linkwatch check` shows an absent `rx_crc_errors` as 0 with the level `ok`. An absent count is unknown, not good.
A count of 0 is also no proof of a good cable: some cards (for example USB `r8152`) never fill the field.
Source: step E1 of the Ethernet telemetry spec (task 0221).

## Done when

- [x] An absent, empty or non-numeric `rx_crc_errors` reads "not read" and the line is not `ok`.
- [x] The text of a count of 0 says that it does not prove a good cable.
- [x] A count above 0 gives `WARN`, as before.
- [x] A Wi-Fi interface has no such line; an interface without a carrier keeps its counts.
- [x] English and Ukrainian texts; the CHANGELOG names the effect on the API.
- [x] No golden file changes.

## How to check

`cargo test -p lw-check host::` (red without the change); full CI.

Owned files: `crates/lw-check/src/**`, `CHANGELOG.md`, this file.
