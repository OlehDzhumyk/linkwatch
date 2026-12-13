---
id: 0426
title: After 1.0: network manager reasons over D-Bus (NetworkManager, wpa_supplicant, iwd, networkd)
status: todo
priority: p3
size: m
depends: 0423
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory N15, gap G12. After 1.0: the journal reader (0423) gives the 1.0 part.
D-Bus signals give state and reason codes without free text. A pure Rust D-Bus crate is needed.
Model: Opus (new dependency). Kind: collector.

## Done when

- [ ] Step 1: a short note on the D-Bus crate (pure Rust, maintenance, size, `cargo deny`); stop for the coordinator if it fails.
- [ ] Device state and reason of NetworkManager; disconnect reason of wpa_supplicant or iwd; link state of networkd; stored as codes with ms time; no SSID.
- [ ] Test that fails on master: a recorded D-Bus signal message of a NetworkManager device state change gives one stored state event with its reason code.
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen".
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No new `Verdict`, cause name or `HostAlertCause` value (owner 2026-12-08). No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: crates/lw-sense/src/managers/**, crates/lw-run/src/managers_task.rs, crates/lw-model/src/model/manager_event.rs, Cargo.toml, Cargo.lock, deny.toml, tasks/0426-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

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
  not stop the other sources. A unit or group change is the owner's (not in this task). The unit
  allows `AF_UNIX`, so the bus socket is not blocked.
- Gate: none. No evidence level gives the `netdev` group, so a gate would not add a source. The
  reader is event driven: one connection, and a few `Get` calls for each new device.
