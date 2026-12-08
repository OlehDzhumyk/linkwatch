---
id: 0423
title: Journal reader: kernel transport and network units, template hits only
status: todo
priority: p1
size: l
depends: 0419,0434
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory H14, gap G8, level `diagnose`. Owner 2026-12-08: evidence per incident = kernel log
+ network service journal + raw sample window.
A Wi-Fi firmware restart with the same `ifindex` (HOST-ISOLATION H2), a USB reset (H3), a transmit
timeout, an OOM kill, supplicant disconnect reasons and DHCP renew failures are in the journal.
One pure Rust reader of the journal files reads the kernel transport (`_TRANSPORT=kernel`, so no
`/dev/kmsg`) and an allow-list of units. `ProtectKernelLogs=yes` and `PrivateDevices=yes` stay.
Model: Opus (own parser, privacy of free text). Kind: collector. Unit file after 0419.

## Done when

- [ ] Step 1 (a short note in the task, then stop for the coordinator if it fails): a pure Rust journal file reader crate is mature (maintenance, `cargo deny`, no FFI, no `journalctl`), or the format can be read with a small own parser.
- [ ] Reads `/var/log/journal` and `/run/log/journal`: compressed data objects, rotation (archived and active files), a file open for write; starts at the tail; a bounded number of entries per poll; 10 s poll on a blocking thread with an explicit timeout.
- [ ] Allow-list: kernel transport; units NetworkManager, wpa_supplicant, iwd, systemd-networkd, dhcpcd, dhclient. Other units are never parsed past their unit field.
- [ ] A fixed template list (firmware restart, USB disconnect and reset, transmit timeout, OOM kill, supplicant disconnect with reason, DHCP renew failure); a hit is stored as a template id plus typed fields (driver, interface role, reason code) and time. Redaction at write time: no raw line, SSID, BSSID, connection name, host name or LAN address is stored.
- [ ] A firmware or driver reset hit on a monitored interface raises the existing `driver_reset` host alert with no cause value; the existing observer rules attribute it.
- [ ] Owner decision 2026-12-08 (option a): journal access only at level `diagnose`; template hits only, never the message text.
- [ ] Unit: `SupplementaryGroups=systemd-journal` only when evidence level `diagnose` is set (0431 adds the switch; until then a documented drop-in). Without access: one "not seen" entry, no error loop.
- [ ] Test that fails on master: a synthetic journal file (made in the test, no private data) with a kernel firmware-restart line for a monitored interface gives one log fact with its template id and driver, and no stored field holds the message text; an entry of a unit outside the allow-list gives nothing; a compressed data object is read.
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen".
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No new `Verdict`, cause name or `HostAlertCause` value (owner 2026-12-08). No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: crates/lw-sense/src/journal/**, crates/lw-run/src/journal_task.rs, crates/lw-model/src/model/log_fact.rs, deploy/linkwatch.service, docs/INSTALL.md, Cargo.toml, Cargo.lock, deny.toml, tasks/0423-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host; `cargo deny check`; security review of the unit change; privacy check of the stored fields.
