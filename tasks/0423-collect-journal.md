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

## Step 1 result

Research 2026-12-09 (Opus, worker w48). Sources: crates.io API, the published `.crate` sources,
GitHub issues, `cargo tree` / `cargo metadata` for `x86_64-unknown-linux-gnu`.

**Recommendation: use `sdjournal` 0.1.24** (MIT), features `lz4`, `zstd`, `xz`, no `mmap`.
Main reason: the only candidate that is pure Rust, permissively licensed, maintained in the last
2 weeks, and reads XZ, LZ4 and ZSTD data objects, online files and rotation. An own parser needs
the same 3 decompression crates and about 1000 lines plus a fixture writer.

**Blocker (coordinator decision):** `sdjournal` 0.1.24 sets `rust-version = "1.100.1"`; the CI
image is `rust:1.100.0-bookworm` (`ci/Containerfile` line 8). The older 0.1.22 (MSRV 1.96) needs
`ruzstd ^0.8.2`, which has RUSTSEC-2026-0344 (fixed in ruzstd 0.9.1), so `cargo deny` fails.
Step 2 needs the CI image moved to Rust 1.100.1 first. This worker may not change CI files.

### Candidates

| Crate | Last release | Owners | Licence (deny.toml) | Compression | FFI / C | Verdict |
|---|---|---|---|---|---|---|
| [sdjournal](https://crates.io/crates/sdjournal) ([repo](https://github.com/oksyd/sdjournal)) | 0.1.24, 2026-11-30 (15 releases since 2026-01-03) | lvillis, forust | MIT: allowed | LZ4, ZSTD, XZ, all pure Rust | none; `rustix` for inotify | **take** (needs Rust 1.100.1) |
| [systemd-journal-sdk-core](https://crates.io/crates/systemd-journal-sdk-core) ([repo](https://github.com/netdata/systemd-journal-sdk)) | 0.10.0, 2026-10-11; repo active 2026-12-09 | ktsaou (netdata) | GPL-3.0-or-later: **not allowed** | LZ4, XZ, ZSTD | `zstd` (C libzstd), `libc` | reject: licence, C zstd |
| [qjournal](https://crates.io/crates/qjournal) ([repo](https://github.com/quitesh/qjournal)) | 0.3.1, 2026-04-05 | sauyon | LGPL-2.1-or-later: **not allowed** | via `xz2`, `zstd` | C liblzma, C libzstd | reject: licence, FFI, 8 months idle |
| [systemd-journal-reader](https://crates.io/crates/systemd-journal-reader) ([repo](https://github.com/logjuicer/logjuicer)) | 0.1.1, 2025-07-23 | TristanCacqueray | Apache-2.0: allowed | ZSTD only | `zstd` (C) | reject: 323 lines, no LZ4/XZ, FFI, idle |
| [journald-binary](https://crates.io/crates/journald-binary) ([repo](https://github.com/SecurityRonin/journald-forensic)) | 0.2.0, 2026-06-28 (2 releases) | h4x0r | Apache-2.0: allowed | none (269 lines) | none | reject: no compression, forensic use |
| [sootmark-journal](https://crates.io/crates/sootmark-journal) ([repo](https://github.com/Sootmark/journal)) | 0.1.0, 2026-10-03 (1 release) | florianamette | MIT OR Apache-2.0: allowed | LZ4 only; XZ/ZSTD "kept compressed" | none | reject: no ZSTD (systemd default), 1 release |

FFI wrappers (`sd-journal` 0.1.0 2021, `journald` 0.7.0 2022, `journald-query`) need libsystemd:
out of scope by the rule.

### sdjournal details

- Maintenance: 63 commits by `forust`; 9 issues, 0 open (2026-12-09). Each issue was answered
  in 1 to 2 days. #1 (high CPU while following, closed 2026-04-24, fixed in 0.1.15). #8 (host hang
  on a 117 MB file, closed 2026-07-27: the cause was the reporter's `RLIMIT_DATA`, not the crate).
  #9 (ruzstd advisory, closed 2026-10-14, in 0.1.24). 5 stars: a small user base. The CHANGELOG
  lists 0.1.23, but crates.io has no 0.1.23.
- Compressed objects: `src/file/decompress.rs` (890 lines) with bounded output; zstd/lz4 tests in
  the crate; no open issue on compression.
- Files open for write: `JournalConfig::allow_mmap_online` is `false` by default, so a
  `STATE_ONLINE` file is read with plain file I/O. The 0.1.18 release skips corrupt files while
  tailing; 0.1.22 to 0.1.24 "harden" parsing and live tailing. No open issue on online files.
- Tail and poll: `Journal::live()` gives `LiveJournal::poll_once()` (one bounded step, fits the
  10 s poll on a blocking thread) and `subscribe_with_options` with bounded queues; `Filter`
  supports OR of exact matches (`_TRANSPORT=kernel`, `_SYSTEMD_UNIT=...`). Matching uses the
  file's field hash index, so entries of other units are not decoded.
- `unsafe`: in `sdjournal` only the `mmap` feature (2 `memmap2` maps); with `mmap` off, none
  outside tests. Its pure Rust dependencies use `unsafe` internally (lz4_flex built with
  `safe-decode`, ruzstd 39, twox-hash 77, siphasher 12, xz4rust 5 occurrences). Our
  `unsafe_code = "forbid"` covers our crates only, so this is allowed.
- Dependency tree (features `lz4,zstd,xz`, no default): 18 crates; 12 are already in our
  `Cargo.lock` (rustix 1.1.6, linux-raw-sys, bitflags, sha2 0.10, digest 0.10 ...). **6 new:**
  `sdjournal`, `lz4_flex` 0.14.2 (MIT), `ruzstd` 0.9.1 (MIT), `twox-hash` 2.1.5 (MIT),
  `siphasher` 1.0.4 (MIT OR Apache-2.0), `xz4rust` 0.2.3 (MIT). All licences are in the
  `deny.toml` allow list. `xz` is optional; without it XZ objects are skipped (systemd default
  is ZSTD since v252 when built with it, LZ4 on older hosts).
- Size: 12 697 lines in `src`.

### Own parser (the alternative)

Spec: [systemd JOURNAL_FILE_FORMAT](https://systemd.io/JOURNAL_FILE_FORMAT/)
([source](https://github.com/systemd/systemd/blob/main/docs/JOURNAL_FILE_FORMAT.md), read 2026-12-09).
Parts that 0423 needs, with an estimate in lines (code, without tests):

| Part (doc section) | Lines |
|---|---|
| Header: signature `LPKSHHRH`, `incompatible_flags` (XZ, LZ4, KEYED_HASH, ZSTD, COMPACT), `state` OFFLINE/ONLINE/ARCHIVED, `tail_entry_*` ("Header", "Extensibility", "Dirty Detection") | 120 |
| Object header and bounds checks; the "Concurrency" section says readers must check every offset, size and type, because an online file "might just be inconsistent temporarily" | 150 |
| Entry array walk: chained `ENTRY_ARRAY` objects, regular (le64) and compact (le32) items ("Entry Array Objects", "Entry Objects") | 120 |
| Data objects: payload offset for regular and compact, `OBJECT_COMPRESSED_*` flags, 3 decoders with an output cap ("Data Objects") | 150 (plus `lz4_flex`, `ruzstd`, `xz4rust`: the same new crates) |
| Field match: `_TRANSPORT`, `_SYSTEMD_UNIT` before other fields (linear scan; the hash table with siphash/jenkins is skipped) | 80 |
| Tail start and rotation: file discovery in `/var/log/journal/<machine-id>/` and `/run/log/journal`, `@...journal` archived files, `.journal~` dirty files, a resume point by (file id, seqnum), new file after rotation | 250 |
| Test fixture writer (regular and compact, compressed DATA): needed for the "fails on master" test in both options | 200 |

Total about 1070 lines, 3 to 4 new files over 500 lines each would break the size rule, so 4+
files. The own parser saves 3 crates (`sdjournal`, `twox-hash`, `siphasher`) and the MSRV bump,
but takes on the format risk (compact mode since systemd v252, keyed hash, new header fields such
as the v260.1 rules seen in netdata issue #18). It also needs fuzzing that `sdjournal` already has
(`tests/parser_regressions.rs`, `tests/golden_journalctl.rs`).

### For step 2

1. Move `ci/Containerfile` to Rust 1.100.1 (coordinator or owner), then add
   `sdjournal = { version = "0.1.24", default-features = false, features = ["lz4", "zstd", "xz"] }`.
2. Keep `allow_mmap_online = false` and the `mmap` feature off (no SIGBUS on a truncated file).
3. Read `entry.get("MESSAGE")` only after the unit or transport match; never store it.
4. Fallback if the MSRV bump is refused: the own parser above (Opus, about 1070 lines).
