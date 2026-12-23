---
id: 0689
title: "macOS: ARP and packet counters, each CPU, AirDrop activity, and the readers that need no Linux"
status: todo
priority: p2
size: m
depends: 0679, 0687, 0757
branch:
---

## Why

Owner 2026-12-22: collect all data that each platform can give; the analysis comes later.
A normal program on a Mac can read more than the plan M1 to M10 of `docs/design/platform-maximum.md` says. No task says if the UPnP reader, the path trace and the speed test run on a Mac.
Specification: [docs/design/collection-inventory.md](../docs/design/collection-inventory.md), rows V70 to V85 without V72 and V82 (they are in 0678).

## Done when

- [ ] V70, V71: counters of ARP, IP, UDP and ICMP. TCP of the whole system is not stored: the kernel gives 0 to a program that is not root (docs/design/platform-facts.md, MF16).
- [ ] V75: bytes of `awdl0` and `llw0`. V78: load of each CPU, swap, linkwatch itself.
- [ ] V73, V74, V76, V77, V79, V80, V83, V84: each value first runs in a small program without extra rights. The report says "ran" or "refused". A value that is refused is `permission`.
- [ ] V81: UPnP, path trace, path MTU, public address and speed test run on the Mac, or the signal set says `not_built`.
- [ ] V85 only after a proof on a cable; without it the value is "not proved".
- [ ] Never switch Wi-Fi off, never start a scan, never put the Mac to sleep.
- [ ] Each value has three states: value, missing, not read (`reader_state` of 0667). A 0 or an unchanged counter is left out; the first record of a run has it.
- [ ] Each reader works inside the LaunchDaemon, or gives `reader_state` with the reason.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`.
- [ ] A guest sees no new address, name or raw total (test).
- [ ] MF14: the events "the router does not answer ARP" and "it answers again" (IPv4), without an address (`docs/design/platform-facts.md`).

## How to check

The tests, each red without the change; full CI on the CI host. `--no-default-features` still passes. Bindings are generated. The report has the measured time of each new read and the bytes per day of one real hour.

Files you own: new `crates/lw-sense/src/macos/**`, `crates/lw-sense/src/lib.rs`, `crates/lw-sense/Cargo.toml`, `crates/lw-router/src/**`, `crates/lw-run/src/**`, new `crates/lw-model/src/model/mac_counters.rs`, `Cargo.toml`, `Cargo.lock`, `docs/design/platform-maximum.md`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0689-*.md`
