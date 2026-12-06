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

## Result (thread 8, 2026-12-06)

- `testdata/golden/frozen-v0.13.0/`: the v0.13.0 `Writer` wrote the records of
  `synthetic-dual-path` (generator and run command in the folder). Its lines show what v0.13.0
  wrote: `ts` without milliseconds on whole seconds, no sample field `t`, `seq` from 0, a
  `start` event with the version 0.13.0.
- `testdata/golden/upgrade-v0.13.0/`: v0.13.0 wrote the records before 10:04:30 and a `stop`
  (`upgrade`); the writer of master opened the same session, kept the old `meta.json`, continued
  `seq` (542) under a new `run` and wrote the rest. Two runs, one session.
- Both `expect*.json` and `snapshot*.json` are equal to those of `synthetic-dual-path` (4 episodes,
  read; same records, so the same report is the correct one). The live replay tests
  (`golden_fixtures_in_steps_equal_a_full_load`, cut inside lines) also run on both folders.
- `sessions_of_the_v0130_writer_stay_in_the_golden_set`: fails when a folder, its `expect.json`, its
  v0.13.0 `meta.json` or the lines of a writer run are gone.
- Mutation (Docker, own target dir, `cargo test -p lw-session golden_sessions_match_expectations`):
  unchanged: pass. `Sample.gw` renamed to `gateway` (an `Option`, so the line still reads): both
  fixtures fail (`expect-reclassified.json`, `snapshot*.json`). `Sample.speedtest_active` renamed
  (a required field, so the lines become malformed): both fixtures fail on all four files.
- Trap: two source copies with one `CARGO_TARGET_DIR` run a stale test binary (the artifact hash
  does not contain the path; copied files keep old mtimes). Use one copy, `touch` the changed file.
- CONTRACTS.md "Session format" names the two frozen folders.
