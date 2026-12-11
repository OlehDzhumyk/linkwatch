---
id: 0210
title: W4: the live first refresh holds only hop notes; the seed handles only hop-change notes (review 5)
status: done
priority: p2
size: s
depends: 
branch: t3/0210-hop-notes-refresh-seed
---

## Why

Opus review 5, quality 4 and 5.

1. `session/live.rs:154,188` `Merge` holds every new event of a refresh before any sample is read.
   Heartbeats are events (default every 10 s): a 7-day session holds about 60 000 envelopes at once,
   600 000 with `heartbeat_s = 1`; the Pi limit is 256 MB. Hold only change notes and push the other
   events at once, or merge the two streams as `by_time` does. Test the peak queue length.
2. `session/seed.rs:68,101` keeps every note, so almost every left-out line allocates an envelope.
   Keep only hop-change notes (`is_change_note`, make it visible) and compare keys without building
   an envelope (delete `Head::place`).

Model: Sonnet. Kind: performance; no golden change.

## Done when

- [x] A test with many heartbeats fails on master on the queue length. No golden change.

## How to check

`TARGET_VOLUME=lw-target-0210 scripts/ci.sh --docker`.
Files you own: `src/session/**`, `crates/lw-core/src/analyze/hop.rs`, `CHANGELOG.md`, `tasks/done/0210-*.md`.
