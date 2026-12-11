---
id: 0189
title: D8: small review 3 leftovers (80-line Analyzer::sample, named threshold, live change note, stale rules-map line)
status: done
priority: p3
size: xs
depends: 0187
branch: t3/w14-cleanup
---

## Why

Opus review 3 should-fix items that touch the same files as 0187 (run after it).

1. Done in task 0204 (`ingest::record_self_traffic`; `sample` has 70 lines). Was: `crates/lw-core/src/analyze/engine.rs:192-271`: `Analyzer::sample` has exactly 80 lines. Extract the self-traffic block (221-229) or the episode tracking (250-270).
2. `stages/episodes.rs:119`: `2 * ticks_of(..) >= ticks_of(..)` is an unnamed threshold: name it in `limits` with a reason.
3. PLAUSIBLE, check first: `crates/lw-session/crates/lw-live/src/lib.rs:45-50` `refresh` reads events, then samples; a change note that arrives after the events cursor can leave a sample with a stale hop answer, so live and `load` differ. Write a failing test; if it fails, take the `Shrunk` path (read again) when a note is older than a pushed sample. If it does not fail, close the item with the reason.
   Done by task 0202: the test failed; each refresh now merges its new events into its new samples
   (`session::live`, `Merge`). The test is `a_hop_change_note_counts_from_where_it_was_written_as_in_a_full_load`.
4. `docs/process/rules-map.md:94`: delete the stale sentence "task 0173 tries a rule and says so" (line 76 holds the result).

Model: Sonnet. Kind: refactor and docs.

## Done when

- [x] Items 1, 2, 4 done; item 3 has a test or a written close. Full CI passes; no golden change.

## How to check

`TARGET_VOLUME=lw-target-0189 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/analyze/engine.rs`, `crates/lw-core/src/analyze/stages/episodes.rs`, `crates/lw-core/src/limits.rs` (or the existing limits module), `crates/lw-session/crates/lw-live/src/lib.rs`, `docs/process/rules-map.md`, `tasks/done/0189-*.md`.

## Result

- Items 1 and 3 were done before (tasks 0204 and 0202).
- Item 2: `ISP_KNOWN_ONE_IN` in `analyze/limits.rs`; `stages/episodes.rs` keeps the integer test
  `ISP_KNOWN_ONE_IN * known >= all`.
- Item 4: the stale sentence on task 0173 is gone from `docs/process/rules-map.md`.

## Follow-ups

- Review r1 f3 (nit): `stages/episodes.rs:97` doc says "at least half" beside `ISP_KNOWN_ONE_IN`; name the constant instead.
