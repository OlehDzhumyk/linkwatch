---
id: 0422
title: Link and host counters during the run: carrier changes, NIC errors, /proc/net/snmp, PSI, softnet, vmstat
status: done
priority: p1
size: m
depends: 
branch: t3/w27-0422
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), inventory N4, N16, H6, H7, gap G7, level `basic`. Owner 2026-12-08: in 1.0.
`carrier_changes`, NIC error counters, speed and duplex are read by `check` only. `/proc/net/snmp`,
PSI, softnet and vmstat are not read in the run. They tell host drops from network loss. This task
takes the sysfs part of 0221; the ethtool part of 0221 stays after 1.0.
Model: Sonnet. Kind: collector. Runs in wave A.

## Done when

- [x] Every 10 s: per path `carrier_changes`, rx and tx errors and drops, `rx_crc_errors`, speed, duplex; host ICMP in errors, TCP retransmits, UDP receive buffer errors, PSI, softnet drops, `oom_kill`, swap in and out (deltas).
- [x] One reader per source in `crates/lw-sense/src/run_counters/`; `crates/lw-check/src/host.rs` calls the same readers (one rule, one place).
- [x] Test that fails on master: a fake sysfs dir where `carrier_changes` goes 5 -> 7 gives a delta of 2 in the stored sample; a missing file gives null, not 0.
- [x] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [x] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen".
- [x] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [x] No new `Verdict`, cause name or `HostAlertCause` value (owner 2026-12-08). No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-sense/src/run_counters/**, crates/lw-run/src/counters_task.rs, crates/lw-model/src/model/run_counters.rs, crates/lw-check/src/host.rs, tasks/done/0422-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host.

## State table (hard cases)

A change is `now - before` for one counter. `null` is unknown. It is never 0.

| Case | Change | `not_seen` | State after |
|---|---|---|---|
| first read of the run | null for each counter; `secs` null | missing sources only | the read is kept |
| counter is equal or higher | `now - before` (0 is a real 0) | - | the read is kept |
| counter is lower (driver reload) | null for this counter | - | the read is kept |
| `ifindex` changed (interface re-created), also with higher counters | null for each counter of the path | - | the read is kept |
| interface gone | null for each field of the path | `<iface>` | nothing to compare with |
| interface is back | null (as a first read) | - | the read is kept |
| one file missing or not readable | null for this field, also on the next read | `<iface>:<field>` or `<field>` | other fields change as usual |
| softnet counter wraps at 32 bits | `now - before` modulo 2^32, per CPU, then the sum | - | the read is kept |
| softnet CPU set changed | null | - | the read is kept |
| other 32-bit counter wraps (32-bit kernel) | null (the same as a lower counter: no way to tell) | - | the read is kept |
| no PSI files (old kernel) | stall fields null | the 3 stall fields | other fields change as usual |
| not Linux (no `/sys`, no `/proc`) | all null | the interface and each host field | - |
| `check` output | text unchanged (it shows 0 for a file that is not there, as before) | - | - |

## Result

- Record: `Record::Counters` on the `host` stream, one line each 10 s (task `counters`, own thread).
- Granted files that are not in "Owned files" (append-only): `crates/lw-run/src/session_run.rs`,
  `crates/lw-model/src/model/record.rs`, `crates/lw-store/src/compat_tests.rs`,
  `testdata/compat/api-fields.txt`. Also changed: `crates/lw-check/src/deep.rs` (brief invariant 5)
  and `crates/lw-check/src/host/tests.rs` (test of the `check` output text).
- Cost, release build, CI host (x86_64, kernel 7.3.4, 3 runs): 53 to 56 ms CPU per hour;
  5.63 MB per day (651 bytes per line, not compressed).
- Method: `cargo test --release -p lw-run counters_cost -- --ignored --nocapture`. It does 360 reads
  of 2 interfaces and makes the stored lines. CPU is from `/proc/thread-self/schedstat`.
- Limits of the method: the interfaces are those of a container (`eth0`, `lo`), not 2 physical
  ports. The reads are back to back (warm cache). Thread wake-ups and the disk write are not counted.
- A 32-bit counter that wraps on a 32-bit kernel gives unknown. Only softnet is computed across a wrap.
