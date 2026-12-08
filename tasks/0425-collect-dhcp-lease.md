---
id: 0425
title: DHCP lease reader (networkd, NetworkManager, dhclient, dhcpcd) and lease change event
status: todo
priority: p1
size: s
depends: 
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory N13, gap G10, level `basic`. Owner 2026-12-08: in 1.0.
Only the networkd lease is read, and only for the server address (`crates/lw-sense/src/link.rs:293`).
Lease start, expiry and a server change (router reboot) are not recorded. The DNS list of the lease
gives the provider class for 0224. Model: Sonnet. Kind: collector. Runs in wave A.

## Done when

- [ ] Readers for networkd, NetworkManager internal client, dhclient and dhcpcd lease files in `crates/lw-sense/src/lease/`; read on mtime change, checked every 10 s.
- [ ] Stored: lease start, lease time, renew and rebind times, server role, DNS servers; no host name, no domain.
- [ ] Test that fails on master: a NetworkManager lease file rewritten with a new server gives one lease change event with roles, and the stored line has no host name.
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen".
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No new `Verdict`, cause name or `HostAlertCause` value (owner 2026-12-08). No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: crates/lw-sense/src/lease/**, crates/lw-sense/src/link.rs, crates/lw-run/src/lease_task.rs, crates/lw-model/src/model/lease.rs, tasks/0425-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host.
