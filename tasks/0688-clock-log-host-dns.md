---
id: 0688
title: "Linux: clock source, more kernel log templates, DNS mode and cache of the host"
status: todo
priority: p1
size: m
depends: 0667, 0672
branch:
---

## Why

Owner 2026-12-22: collect all data that each platform can give; the analysis comes later.
A bad clock source or a full connection table is only in the kernel log today.
Specification: [docs/design/collection-inventory.md](../docs/design/collection-inventory.md), rows V60 to V65 (the proxy of V63 is in 0674).

## Done when

- [ ] V60, V61: clock source and its change; rate, stratum, leap second and kind of the time service. No call of `adjtimex`: the unit blocks it. No server name.
- [ ] V62: one row in the template table for each new text, with one real kernel line as the test and one line that is almost the same and must not match.
- [ ] V63, V64: DNS over TLS and DNSSEC mode as a class; sums of the local cache. A host without `systemd-resolved` gives `reader_state`.
- [ ] V65, own step: NSID in our own DNS question, stored as a salted hash and only on a change. First a test: which public resolvers answer, and that the answer time does not change.
- [ ] Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
- [ ] No line of the systemd unit blocks a reader (read section 3.0 of the inventory and `deploy/linkwatch.service`), or it gives `reader_state` with the reason. The run inside the unit is in 0755.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`.
- [ ] A guest sees no new address, name or raw total (test).
- [ ] (owner 2026-12-26, [docs/design/analysis-concept.md](../docs/design/analysis-concept.md) section 7, P3): each source of `HostSample` (`cpu_pct`, `mem_avail_mb`, `temp_c`, `clock_synced`, `on_battery`, `throttled`) has a reader state. "Not throttled" and "not read" are different in the stored data. An old session reads as "not recorded".

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated. The report has the measured time of each new read and the bytes per day of one real hour.

Files you own: `crates/lw-model/src/model/reader_state.rs`, the file of `HostSample` and its reader, `crates/lw-sense/src/host/clock.rs`, new `crates/lw-sense/src/host/clock_facts.rs`, `crates/lw-sense/src/journal/{template,facts,tests}.rs`, `crates/lw-model/src/model/log_fact.rs`, new `crates/lw-sense/src/managers/resolved.rs`, `crates/lw-sense/src/managers/mod.rs`, `crates/lw-run/src/managers_task.rs`, `crates/lw-sense/src/probe/{dns,dns_facts}.rs`, new `crates/lw-model/src/model/host_facts.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0688-*.md`
