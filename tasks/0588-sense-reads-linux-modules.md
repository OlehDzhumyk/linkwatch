---
id: 0588
title: Platform seam: one-shot reads of lw-sense in Linux modules
status: done
priority: p2
size: l
depends: 0587
branch: t3/task-0588
---

## Why

Most reads of `/proc`, `/sys` and `/run` compile on every OS and give an empty result. Some then say something false, for example "clock not in sync". Design: sections 3.3 and 4 of `docs/design/platform-seam.md`. Kind: refactor, no golden change.

## Done when

- [x] Link, host, LAN, resolver, address, interface index, lease, counter, sentinel and journal path reads (each row of section 3.3 that is not a socket or a probe) are in Linux modules with a pair. The parsers stay portable.
- [x] On another OS each reader that returns `Option` or `Result` gives `None` or an error. `clock_synced` gives `None`, not `Some(false)`.
- [x] Readers whose type has no unknown (`LinkState`, `Link6`, `IfaceRole`, `Traffic`, lists) keep their type and their value for a missing file. The report lists them for 0405.
- [x] `lw-sense` and `lw-speed` pass `cargo check` for both targets with no warning.
- [x] The public functions of `lw-sense` keep their signatures. `link::SYS_NET` stays public: `lw-run` uses it (`hot_add.rs`, `ifaces.rs`).
- [x] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [x] Owned files: `crates/lw-sense/src/**`

Review note (0404 r2): `HostSample.throttled` is also a shape with no unknown; list it for task 0405.

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: an `Option` or `Result` reader that gives a value on another OS where nothing was read; a changed type in `lw-model`; a changed Linux parser.

Model: Opus (unknown against false). Owner-only file: no.
