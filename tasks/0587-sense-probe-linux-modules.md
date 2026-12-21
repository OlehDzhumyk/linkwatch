---
id: 0587
title: Platform seam: interface bind, error queue and error codes of the probes per OS
status: done
priority: p2
size: m
depends: 0586
branch: t3/task-0587
---

## Why

The probes use `SO_BINDTODEVICE`, the Linux error queue and POSIX error numbers. On Windows the numbers compile but do not match. Design: sections 3.3, 4 and 8 of `docs/design/platform-seam.md`. Kind: refactor, no golden change.

## Done when

- [x] One file binds a socket to an interface, with two entry points: `socket2::Socket` and the tokio `TcpSocket` of `probe/tcp.rs`. The 7 probe files call it. On an OS without a bind it gives `bind_failed`.
- [x] The error queue code of `probe/icmp.rs` is a Linux module; the pair gives `EchoEnd::Failed` with a code of `is_local_error`.
- [x] The table error number -> code exists per OS. The Linux table and its test do not change. A test covers each row of the Windows table.
- [x] `lw-sense` has no compile error in `probe/` for both targets.
- [x] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [x] Owned files: `crates/lw-sense/src/probe/**`, `crates/lw-sense/src/sentinels/tunnel.rs`

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: a probe that is sent without the bind; one shared errno table for Linux and Windows; a new error code that `is_local_error` does not know.

Model: Opus (a mistake turns a local error into network loss). Owner-only file: no.
