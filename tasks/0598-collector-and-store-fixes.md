---
id: 0598
title: "Collector and store: the open defects of the backlog triage (0595)"
status: doing
priority: p2
size: m
depends: 0539, 0593
branch: t3/task-0598r
---

## Why

Task 0595 checked the old follow-ups against master (b841f044). These defects are still in the collector and in the store.
The source of each box is in brackets. Kind: behaviour change. A box starts with a test that fails on master.
Two workers can split the file list: `lw-store`, and the rest.

## Done when

Session and run
- [x] An upgrade from 1.0.0 with a default config keeps the running session: `MAY_BE_ABSENT` (`crates/lw-run/src/session_choice.rs:38`) also has `/targets/stun`. A test: the stored 1.0.0 config and the default config are `same_measurement` (0537, neon C f1). Do this box first.
- [x] More than 255 internet targets do not give a false outage: `crates/lw-run/src/tick.rs:385-386` casts the count with `as u8`, so 256 targets count as 0. Use a wider type or a saturating cast; no new config limit (arch review B f4).
- [x] The class of a path reads the ISP hop of that path, not the process-wide `isp_hop` (`crates/lw-run/src/public_addr_task.rs:56`). A test: wlo1 behind CGNAT and eth0 with a global hop give `cgnat` for wlo1 (0536 f1). Before task 0600.
- [x] A flapping path asks the STUN server at most 12 times per hour (0536 f3).
- [x] Push dedup `Told` reads its file when the session directory is set, not only at the start (`crates/lw-run/src/observer.rs:13`) (0537). Already true on master: `open_store` sets the live session (`session_run.rs:246`) before `spawn_tasks` (`:92`), and each session starts its own host task.
- [ ] `push_of` does not parse free note text (`crates/lw-run/src/host_push.rs:129-138`): one typed form, or one constructor and parser pair in `lw-sense` (0537).
- [x] `alert_test::scrub` does not replace every `/` when the URL path is `/` (`crates/lw-run/src/alert_test.rs`) (0537).
- [ ] A mark that the store queue refuses gives a warning in the journal and an error to the sender; a mark that waits for its trigger survives a restart of the mark task, or the event list says that it is lost (0482, from 0428 r1 f7).
- [ ] `dhcp_server_changed` and the lease reader use one source: `link::dhcp_server` (`crates/lw-run/src/background.rs:52`) reads networkd only (0437 item 10).
- [x] The report test of "reset, then host stall" checks the start of the report episode, not only the live `since` (`crates/lw-run/src/tick/open_run/tests.rs:311`) (0535 f2).
- [x] The `LINKWATCH_0192_OUT` debug output is deleted (`crates/lw-run/src/summary/tests.rs:13`) (0297).
- [x] `summary.json` has the last count of dropped records: `crates/lw-run/src/summary.rs:128` takes it before `finish` of the store, and the close adds the records that the disk window skipped (0598s review r1 f7).

D-Bus and drivers
- [x] Each D-Bus match rule names its sender (`crates/lw-sense/src/managers/mod.rs:39-52`): a signal of another local user stores no event (0537).
- [ ] `manager` health: only a successful Ping reply counts as seen (`managers/mod.rs:89-93`, now every other reply is `Ok`) (0537).
- [ ] The `rx_packets` rule (`crates/lw-sense/src/reset_watch.rs:106`) ignores a 32-bit counter wrap and is skipped after an ifindex `driver_reset`. The carrier rule needs no `WifiDisconnect` and no `LinkChange` down between the two polls (0220 part b, r1 f2). Before task 0600.

Store
- [x] The user sees that recording stopped on a full disk: `disk_skipped` (`crates/lw-store/src/writer.rs:81,225,435,442`) goes to the log only. Use an existing event kind, for example `dropped_records`, with the length of the window. A new event kind needs an owner yes (arch review B f5).
- [x] A failed file counts only the lines that are lost, not all `unflushed` lines (`writer.rs:328-338`) (arch review B f10).
- [x] A future-day file that `end_clock_step` closed plain is compressed during the run (`crates/lw-store/src/writer/clock_step.rs`, `compress_settled` checks `is_step(l.day, today)` one way only) (0537, neon C f2).
- [x] The evidence bundle keeps the codes of a `manager` event: an arm in `crates/lw-store/src/evidence/redact.rs` (now the line keeps only its kind); no name, path or address (0534 f4).
- [x] The bundle copies `error` of `pmtu` and `path_trace` only from a fixed list of codes; other text becomes `other` (`redact.rs:244,281`) (0535 f6).
- [x] The salt temp file opens with `create_new` (`crates/lw-store/src/addr_salt.rs`) (0536 f5).
- [x] `remove_temp_files` keeps the temp file on any claim error except "not found", not only on a held claim; without a day file no compression runs, so the temp file goes (`crates/lw-store/src/recover.rs:244-247`) (0297).
- [x] The doc of `crates/lw-store/src/retention/protect.rs:27-30` says that `open_append` continues the file in the same run (0535 f5).
- [ ] Owned files: `crates/lw-run/src/**`, `crates/lw-sense/src/managers/**`, `crates/lw-sense/src/reset_watch.rs`, `crates/lw-store/src/**`, `CHANGELOG.md`, `tasks/0598-*.md`

Not owned: `crates/lw-run/src/scan_watch.rs`, `crates/lw-run/src/scan_watch/**`, `crates/lw-run/src/busy_channel/**` (task 0593).

## How to check

Full CI on the CI host. Then `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh` (session rule). No golden change.
