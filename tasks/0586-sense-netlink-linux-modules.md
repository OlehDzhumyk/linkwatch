---
id: 0586
title: Platform seam: the netlink sockets of lw-sense in Linux modules
status: doing
priority: p2
size: m
depends: 0583
branch: t3/task-0586
---

## Why

`netlink-sys` does not compile on macOS. Three places use it: Wi-Fi, link events, kernel events. Design: sections 3.3 and 4 of `docs/design/platform-seam.md`. Kind: refactor, no golden change.

## Done when

- [ ] `netlink-sys` is a Linux target dependency.
- [ ] `GenlSocket` (`wifi/netlink.rs`) is in its own Linux file with a pair for the other systems; the parsers stay portable.
- [ ] `rtnl_events/socket.rs` and `sentinels/socket.rs` are Linux modules behind their existing `Source` traits; the pair returns an error on open.
- [ ] `cargo check -p lw-sense --target aarch64-apple-darwin` gives no error from these three sources (errors of `probe/` stay until 0587).
- [ ] Linux behaviour is unchanged; no `expect*.json` or `snapshot*.json` changes.
- [ ] Owned files: `crates/lw-sense/Cargo.toml`, `crates/lw-sense/src/wifi/**`, `crates/lw-sense/src/rtnl_events.rs`, `crates/lw-sense/src/rtnl_events/**`, `crates/lw-sense/src/sentinels.rs`, `crates/lw-sense/src/sentinels/**`, `Cargo.lock`

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: a change in the order, the timeout or the buffer size of a netlink call; a pair that returns an empty result in place of an error.

Model: Opus (kernel sockets, no test on real hardware). Owner-only file: no.
