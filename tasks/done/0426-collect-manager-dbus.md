---
id: 0426
title: After 1.0: network manager reasons over D-Bus (NetworkManager, wpa_supplicant, iwd, networkd)
status: done
priority: p3
size: m
depends: 0423
branch: t3/task-0426
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), inventory N15, gap G12. After 1.0: the journal reader (0423) gives the 1.0 part.
D-Bus signals give state and reason codes without free text. A pure Rust D-Bus crate is needed.
Model: Opus (new dependency). Kind: collector.

## Done when

- [x] Step 1: a short note on the D-Bus crate (pure Rust, maintenance, size, `cargo deny`); stop for the coordinator if it fails.
- [x] Device state and reason of NetworkManager; disconnect reason of wpa_supplicant or iwd; link state of networkd; stored as codes with ms time; no SSID.
- [x] Test that fails on master: a recorded D-Bus signal message of a NetworkManager device state change gives one stored state event with its reason code.
- [x] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [x] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen".
- [x] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [x] No new `Verdict`, cause name or `HostAlertCause` value (owner 2026-12-08). No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-sense/src/managers/**, crates/lw-run/src/managers_task.rs, crates/lw-model/src/model/manager_event.rs, Cargo.toml, Cargo.lock, deny.toml, tasks/0426-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host; `cargo deny check`.

## Result

### Step 1: the D-Bus crate (2026-12-13)

Choice: `zbus = { version = "6.6.0", default-features = false, features = ["tokio"] }` in lw-sense.

- Pure Rust: yes. No `-sys` crate and no C library (no libdbus). The socket is a Unix socket of
  tokio; authentication is EXTERNAL (uid), in Rust.
- Licence: MIT (zbus, zbus_macros, zbus_utils, zruntime, zcheapstr, endi). The other new crates
  are MIT or Apache-2.0.
- Maintenance: the z-galaxy group (the zbus authors). 6.6.0 on 2026-11-30, 6 releases since
  2026-10-29; zruntime 0.2.5 on 2026-12-11. About 137 M downloads.
- Size: `Cargo.lock` gets 11 packages (302 -> 313; +132 lines): async-trait, endi, hex,
  ordered-stream, serde_repr, uds_windows (Windows only, not built on Linux), zbus, zbus_macros,
  zbus_utils, zcheapstr, zruntime. Their `.crate` files are 1.33 MB in all. No new duplicate
  version (`cargo deny check bans`: the same duplicate list before and after).
- `cargo deny check` (cargo-deny 0.20.2, deny.toml unchanged): `advisories ok, bans ok, licenses ok,
  sources ok`.
- tokio fit: feature `tokio` uses the tokio runtime of the process (no second executor, no own
  thread pool). Without default features: no object server, no proxy macros, no tracing feature.
- Unsafe: `Message::from_bytes` is `unsafe` (file descriptors), and the workspace forbids
  `unsafe`. So the test does not parse raw bytes: it builds the same signal message (path,
  interface, member, body `uuu`) with the safe `Message::signal(..).build(..)`, and the reader takes
  a `zbus::Message`.
- Other crate: `rustbus` 0.19 (pure Rust, synchronous, fewer releases). Not chosen: a blocking
  thread per connection and less maintenance.
- Permission (bus policy files of the distributions, not checked on a host here): NetworkManager
  and systemd-networkd let any local user receive their signals and call `Properties.Get`.
  wpa_supplicant and iwd allow this only to root and a group (`netdev` on Debian, `wheel` on
  some others); the unit (`User=linkwatch`) is in neither. Then their calls fail with
  `AccessDenied` and the reader stores `not_seen` with `why: permission` for that source; it does
  not stop the other sources. A unit or group change is the owner's (not in this task;
  owner decision 2026-12-22, task 0534: option a, no automatic group, a manual opt-in in the guide). The unit
  allows `AF_UNIX`, so the bus socket is not blocked.
- Gate: none. No evidence level gives the `netdev` group, so a gate would not add a source. The
  reader is event driven: one connection, and a few `Get` calls for each new device.

### Result (2026-12-13)

- Reader: `crates/lw-sense/src/managers/` (one connection, 8 match rules, queue 64 each, 5 s
  connect and 2 s call timeouts). Task: `crates/lw-run/src/managers_task.rs` (state table in its
  header), spawned at every evidence level, restarted by `supervise`. Event: `EventKind::Manager`
  (`crates/lw-model/src/manager_event.rs`), time = envelope `ts` (ms).
- A signal of an interface that is not a path of the run gives no event (no `iface: None`).
- Stop: every wait ends at the stop request, also a hung bus call (test
  `the_stop_request_ends_a_bus_call_that_hangs`).
- Not done here: the evidence bundle keeps only the kind `manager` (its codes need
  `crates/lw-store/src/evidence/redact.rs`, not owned); no analysis reads the event.

Cost, measured on the CI host with a release test build (a temporary probe, not committed):

- CPU, busy: 100,000 NetworkManager `StateChanged` signals through parse, name cache, filter and
  rate bound: 60 ms (0.6 us each), for a path of the run and for another interface alike. The
  message decode on the socket is not in this number.
- CPU, no bus (the CI container has no system bus): a failed connect is 71 us, one try each 60 s:
  about 4 ms per hour. CPU idle on a real bus: not measured (no bus on the CI host container);
  the task then waits on the socket, plus one timer each 60 s.
- Disk: a `device_state` line is 270 B, a `not_seen` line 213 B. A quiet day writes the start
  lines only (at most 4 `not_seen`, under 1 KB). One NetworkManager connect is about 8 state
  changes, about 2.2 KB (an estimate). Upper bound with the rate bound (60 events of one source in
  10 minutes): 4 sources x 60 x 144 = 34,560 lines, about 9.3 MB a day (a flip loop of all four
  sources; one source: about 2.3 MB).
