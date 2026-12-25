---
id: 0684
title: "Linux: busiest CPU, interrupts of the adapter, and the load of linkwatch itself"
status: done
priority: p1
size: m
depends: 0683
branch: t3/task-0684
---

## Why

Owner 2026-12-22: collect all data that each platform can give; the analysis comes later.
One full CPU can delay each packet while the mean load is low. Only the mean is stored today. Nobody can say later if linkwatch itself waited for a CPU.
Specification: [docs/design/collection-inventory.md](../docs/design/collection-inventory.md), rows V20 to V26 and V28.

## Done when

- [x] V20, V21, V23: busiest CPU, share of soft interrupts, interrupts, disk wait and stolen time; network soft interrupts; waiting programs. `/proc/pressure/irq` when it is there.
- [x] V22: interrupts of each measured adapter, found by `device/msi_irqs` or the interface name. An adapter without a match is "missing". No name of another device.
- [x] V25: CPU time, time in the queue, memory and forced switches of linkwatch.
- [x] V24, V26, V28: clock rule, deepest CPU sleep, swap, waiting time of the session disk, file system errors; each 60 s or on a change.
- [x] A host with 1 CPU and a host with 64 CPUs: one test each. The size of a record does not grow with the count of CPUs.
- [x] Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
- [x] No line of the systemd unit blocks a reader (read section 3.0 of the inventory and `deploy/linkwatch.service`), or it gives `reader_state` with the reason. The run inside the unit is in 0755.
- [x] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [x] The brief has the context list of `docs/process/coordinator.md`.
- [x] V27, first half: this is a virtual machine, yes or no (docs/design/collection-inventory.md).
- [x] A guest sees no new address, name or raw total (test).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated. The report has the measured time of each new read and the bytes per day of one real hour.

Files you own: `crates/lw-sense/src/run_counters.rs`, `crates/lw-sense/src/run_counters/host.rs`, `crates/lw-sense/src/run_counters/tests.rs`, new `crates/lw-sense/src/run_counters/cpu_split.rs`, new `crates/lw-sense/src/run_counters/irq.rs`, new `crates/lw-sense/src/run_counters/own.rs`, `crates/lw-sense/src/host.rs`, `crates/lw-sense/src/host/**`, `crates/lw-run/src/counters_task.rs`, new `crates/lw-model/src/model/cpu_counters.rs`, `crates/lw-model/src/model/run_counters.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (exports only), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-store/src/evidence/redact_tests.rs`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `crates/lw-store/src/compat_tests.rs`, `testdata/compat/session-fields.txt`, `testdata/compat/api-fields.txt`, `src/web/ui/src/api/**` (generated), `src/web/ui/dist/**` (generated), `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0684-*.md`

## Follow-ups

- The count of CPUs is not in the record. An analysis that wants "one CPU of N" needs it from `meta.json` or from a new field.
- The interrupts of a virtio adapter are "missing": its interrupts belong to the virtio device, one folder above the interface.
- Two ports of one PCI device can share the interrupts of `device/msi_irqs`: each port then has the sum of both.
- `own_cpu_wait_us` and `own_forced_switches` lose the part of a thread before its first read and after its last one (lower limits).
- A disk whose `queue/iostats` was set to 0 after some work keeps its old totals: `disk_*` then say "did not change". A read of `iostats` would tell.
- On a system that is not Linux, a round without a read says `no_answer` and not `not_built` for the readers of a path (`note_paths`, as before 0684).
