---
id: 0678
title: "macOS observer, part 1c: sleep, the signal set, and `run` starts on a Mac"
status: todo
priority: p1
size: m
depends: 0612, 0632, 0756, 0757, 0761
branch:
---

## Why

Owner 2026-12-22: "треба збирати всі дані які можем на кожній платформі". Part 1 of task 0407. Plan: `docs/design/platform-maximum.md`, section 4.5. D1 a: a LaunchDaemon, no location permission. D2 a: the router MAC is missing.

Split 2026-12-23: probes are in 0756, the link readers in 0757. This task joins them. Facts: `docs/design/platform-facts.md`.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the Clippy fault `drop(nl)` in `background.rs` is gone. The other boxes are open.

## Done when

- [ ] `linkwatch run` records a session on a Mac with M1, M2 and M3; the refusal of task 0590 goes for macOS.
- [ ] The session loads in `analyze` and `compare` on Linux; the signal set marks each value that the Mac does not give.
- [ ] From 0407: `cargo test -p lw-sense` passes on macOS (about 50 reader tests use fake sysfs or /run trees: gate them to Linux or use a real reader); `host_name`, `/etc/resolv.conf` and `is_root` work on macOS.
- [ ] From 0407: the own IPv6 prefixes reach the alert redaction before the first push (`docs/design/platform-seam.md`, section 9).
- [ ] From 0407: Clippy `-D warnings` passes on macOS (`drop(nl)` in `crates/lw-run/src/background.rs` gives `clippy::drop_non_drop`).
- [ ] Sleep: `mono_ns` uses `CLOCK_UPTIME_RAW` and `boot_ns` `CLOCK_MONOTONIC_RAW` on macOS. With the clock of today a Mac never records a sleep (MF21). A pure test proves it; no real sleep on the development Mac.
- [ ] The boot id is `kern.bootsessionuuid`. An unknown boot id or clock never permits age deletion.
- [ ] First step: test MT5 of `docs/design/platform-facts.md` (which reads work without root). If a needed read fails, stop and report. Root is never a silent fallback.
- [ ] The rule of 0761 is used: a Mac gives no router MAC, so no text says "the same network" across a change of the link.
- [ ] From 0824: `lw_clock::boot_ns` calls `mono_ns` on macOS. If `mono_ns` changes to a clock that stops in a sleep, `boot_ns` gets its own clock that goes on: `CLOCK_MONOTONIC_RAW`, because `CLOCK_MONOTONIC` can be wrong for a moment at a clock step there (review 0824, f5). The rates of the router need it. The rule "sleep = boot clock minus awake clock" becomes one function of `lw-clock` for `poll_time.rs` and `tick/timing.rs` (f8).
- [ ] The TCP and DNS probes over IPv6 (`tcp6`, `dns6`, `dns6_class`) run too, or the signal set marks them as missing.

## How to check

A session of 10 minutes on the development Mac, in `testdata/golden/local-*` only; full CI.

Files you own: `crates/lw-sense/**`, `crates/lw-run/src/**`, `crates/lw-check/src/**`, `Cargo.toml`, `Cargo.lock`, `docs/design/platform-maximum.md`, `CHANGELOG.md`
