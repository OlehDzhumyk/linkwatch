---
id: 0308
title: "1.0 C3: the session format has a version, one written rule, and a frozen v0.13.0 fixture"
status: done
priority: p1
size: m
depends: 0237
branch: t3/task-0308
---

## Why

docs/RELEASE-1.0.md C3. A 1.0 user upgrades with a session on disk. Today the session has no
format version and no written rule for change. The reader has no `deny_unknown_fields`, so an
older binary reads newer lines, but nothing tests a session written by v0.13.0, or a session
resumed across an upgrade (lines of both versions in one session).

## Done when

- [x] `meta.json` (or the first line) carries a format version; the rule "change by adding only"
      is written in docs/CONTRACTS.md with the version policy.
- [x] A frozen session written by the v0.13.0 binary is in `testdata/golden/frozen-v0.13.0/`
      (synthetic content, no private data) with a pinned `expect.json`.
- [x] A session with lines of v0.13.0 and of the current version loads with a pinned `expect.json`.
- [x] Each test fails when a field is renamed in `lw-model` (checked by a mutation, written in the Result).

## How to check

`TARGET_VOLUME=lw-target-0308 sh scripts/verify-changed.sh`, then full CI.

## Plan (lead, thread 7, 2026-12-06; done in thread 8)

Already done by 0237 and 0328: the version `v` in `meta.json` and every line, the rule in
CONTRACTS.md "Session format", one reader rule for every reader. Left: the two fixtures and the
mutation check.

1. Source records: the lines of `testdata/golden/synthetic-dual-path/` (synthetic, public).
2. Frozen fixture `testdata/golden/frozen-v0.13.0/`: the v0.13.0 writer writes them.
   - `git archive v0.13.0` into a scratch folder (single crate; store in `src/store/`).
   - Inject a test module into `src/store/` (not in this repo): read the source envelopes with
     the v0.13.0 `Envelope` type (unknown newer fields drop), then call `prepare(..)` and
     `Writer::new(WriterInit { .. })` directly. For each record: set the test clock to the
     source `ts`, then `w.process(vec![rec])`; end with `w.finish(None)`. Do not use
     `open_with` and the queue: the writer stamps `ts` when it processes a record, so a clock
     set before `send` races. `mono_ns` comes from the real clock (order only; `analyze::hop`).
   - Run it in Docker (`deskd-dev-check`, volume `lw-target-1-0`), output to a mounted folder.
3. Upgrade fixture `testdata/golden/upgrade-v0.13.0/`: the same, with seq up to about 600
   written by v0.13.0 (run 1), then the current `lw-store` writer opens the same session and
   writes the rest (run 2, continues `seq`). Inject the second generator the same way in a
   scratch copy of master.
4. Keep both generators and one run command in the fixture folders (README), so a reviewer can
   see how the files were made. Do not add an `#[ignore]` test (section 0: ignored count).
5. `LINKWATCH_UPDATE_GOLDEN=1 cargo test golden` adopts the new folders (new fixtures only;
   no change to the existing expect/snapshot files). Read each episode of the new expect.json.
6. Mutation: rename one `Sample` field in `lw-model` (serde name); the golden test of both
   fixtures must fail. Write the result here.

## Result (thread 8, 2026-12-06; Opus review rounds 1 and 2 fixed)

- `testdata/golden/frozen-v0.13.0/`: the v0.13.0 `Writer` wrote the records of
  `synthetic-dual-path`, with what a v0.13.0 run adds (`run/mod.rs`, `run/tick.rs` of v0.13.0):
  `meta.json` with the whole default config, `Sample.t`, a heartbeat every 10 s, `start` with
  version 0.13.0. Its summary equals the one of `synthetic-dual-path`; `snapshot.json` differs only
  in `to` (lines written 120 ms after `t`).
- Each run ends with `stop` (`sigterm`) as its last line, after every other record (r2 f9).
- `testdata/golden/upgrade-v0.13.0/`: run 1 by v0.13.0 (to 10:05:07, `stop` `sigterm`), no line
  for 10 s inside the outage of both paths, run 2 by the master writer: old `meta.json` kept, `seq`
  continues under a new `run`, `start` with `gap_s` 18 from the heartbeat file, one
  `channel_change` with `not_before` (a field v0.13.0 did not have; run 1 has one in the old form).
- Upgrade report, read: the outage is two episodes per path, 8 s and 2 s (the 2 s part counts as a
  micro-drop and a third network incident); the gap is named ("monitor was not running for 18s",
  blind `monitor_gap`). Network blame is correct for both parts (both paths wan_down, observed).
- `sessions_of_the_v0130_writer_stay_in_the_golden_set`: fails when a folder, its `expect.json`, the
  kept `meta.json`, a writer run or the restart gap is gone, and when the frozen session reads to
  another summary than its records written now (an update run cannot adopt a reader break).
- Mutation (Docker, one source copy, own target dir, `cargo test -p lw-session golden`):
  unchanged: 4 pass. `Sample.gw` renamed (`Option`): both fail (`expect-reclassified.json`,
  `snapshot*.json`). `Sample.speedtest_active` renamed (required, lines malformed): both fail on
  all four files. `Sample.t` renamed: both fail (`snapshot*.json`); the three synthetic fixtures do
  not catch it (their lines have no `t`).
- Limit: the lines carry samples, events, heartbeats and one speed result; no Wi-Fi, host, survey,
  scan or LAN lines (CONTRACTS.md says so). The version string cannot tell the writers apart
  (master is also 0.13.0); the runs are told apart by `run` and the restart.
- Trap: two source copies with one `CARGO_TARGET_DIR` run a stale test binary (the artifact hash
  does not contain the path; copied files keep old mtimes). Use one copy, `touch` the changed file.

## Follow-ups

- Review r1 f2 (should): frozen v0.13.0 Wi-Fi and host lines (`wifi`, `host` streams written by the
  v0.13.0 writer), so a rename of a `WifiStation` or `HostSample` field fails too. With C4 part 2
  (0309: session field list). -> 0309 (its Done when names the Wi-Fi and host lines).
- An outage across a restart is two incidents (8 s + 2 s micro-drop): task 0332. (fixed 9051cbc.)
- The gap since the last heartbeat (18 s) is longer than the time without lines (11 s): task 0331. (fixed 9051cbc.)
- Review r2 f12 (nit): `meta.config.classify` of v0.13.0 equals the master defaults, and
  `reclassify` falls back to defaults when the key does not read; no fixture catches a renamed
  `Classify` key. With 0309 (config keys are in `testdata/compat/`). (fixed fe00b7b: `testdata/compat/config-keys.txt` lists every `classify.*` key; a rename fails `lw-config` `compat_tests`.)
