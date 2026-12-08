---
id: 0422
title: Link and host counters during the run: carrier changes, NIC errors, /proc/net/snmp, PSI, softnet, vmstat
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory N4, N16, H6, H7, gap G7.
`carrier_changes`, NIC error counters, speed and duplex are read by `check` only (HOST-ISOLATION
3.3 "during a run future"). `/proc/net/snmp`, PSI, softnet and vmstat counters are not read in the
run. They tell host drops from network loss. This task takes the sysfs part of 0221; the ethtool
netlink part of 0221 stays after 1.0. Model: Sonnet. Kind: collector.

## Done when

- [ ] Every 10 s: per path `carrier_changes`, rx and tx errors and drops, `rx_crc_errors`, speed, duplex; host ICMP in errors, TCP retransmits, UDP receive buffer errors, PSI some/full, softnet drops, `oom_kill`, swap in and out (deltas).
- [ ] Readers in `crates/lw-sense/src/` (one file per source), shared with `crates/lw-check/src/host.rs` where it reads the same files (one rule, one place).
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A fake source (files in a temp dir or recorded netlink bytes) drives the tests; no device in CI.
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen" for the evidence bundle.
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Owned files: crates/lw-sense/src/**, crates/lw-check/src/host.rs, crates/lw-run/src/**, crates/lw-model/src/**, testdata/compat/**, CHANGELOG.md, tasks/0422-*.md

## How to check

Full CI on the CI host.
