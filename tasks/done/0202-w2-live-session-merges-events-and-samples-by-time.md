---
id: 0202
title: W2: LiveSession gives the same verdict as a full load after an ISP hop change (review 4, must fix)
status: done
priority: p1
size: s
depends: 
branch: t3/live-session-isp-hop-verdict
---

## Why

Opus review 4 (cd54699..756f448), quality 1 and architecture 5. 0187 made the hop state a flag that
changes in push order. `LiveSession::refresh` reads all new events before all new samples
(`src/session/live.rs:45-49`, `READ_ORDER`), and its first refresh reads the whole session, so every
`isp hop` note lands before sample 0 of its run. Failing input (synthetic): two paths, run r1; hop A
answers t=0..50; note `isp hop 198.51.100.9 (was 198.51.100.1)` at t=55; the new hop never answers;
both paths record `wan_down` t=100..160. `session::load` gives `isp_known=false` and
`UpstreamProblem`; `LiveSession` gives `InternetProblem`.

Fix: merge each refresh's new Events and Samples with `by_time::ByTime` (`event_first`), as `load`
does. Delete the "Limit" paragraph. Make the `hop.rs` module doc true.

Model: Opus. Kind: bug fix. This replaces item 3 of task 0189.

## Done when

- [x] The input above is a live-against-load test that fails on master, also with `reclassify`. No golden change.

## How to check

`TARGET_VOLUME=lw-target-0202 scripts/ci.sh --docker`.
Files you own: `src/session/**`, `crates/lw-core/src/analyze/hop.rs` (doc only), `CHANGELOG.md`, `tasks/done/0202-*.md`, `tasks/done/0189-*.md`.
