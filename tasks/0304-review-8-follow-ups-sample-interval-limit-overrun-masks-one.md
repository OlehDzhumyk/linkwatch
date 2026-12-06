---
id: 0304
title: Review 8 follow-ups: sample interval limit, overrun masks one tick too many, overrun RTTs in stats, ingest allocations
status: doing
priority: p1
size: m
depends: 0286, 0301
branch: t3/task-0304
---

## Why

Opus reviews of the range after review 7 (quality S1-S4, architecture should items). Depends on 0286 and
0301 (same `tick.rs`, `tick/timing.rs`).

1. S1 `crates/lw-core/src/analyze/ingest.rs:19` `MAX_SAMPLE_INTERVAL_S = 10.0`: with the Light profile
   (`probe_ms` 5000) one skipped tick gives a gap above 10 s, the nominal 5 s is used and the own-traffic rate
   doubles (7 MB in 10.003 s: 11.2 Mbit/s, real 5.6). Use `max(10.0, 3.0 * tick_s)`; move the constant to
   `analyze/limits.rs` with a reason; add a 5 s tick row to
   `own_traffic_rate_uses_the_real_interval_between_two_samples`.
2. S2 `crates/lw-run/src/tick/timing.rs:58`: a stalled tick N is overrun, and tick N+1 is also flagged late
   though its probes ran fast. The overrun share doubles. Do not set `late` when the previous tick was
   overrun by a long run; keep the flag in `TickClock`. Change the test row `[false, true, true, false]`.
3. S3 `ingest.rs:232-239`: an overrun tick still feeds `hour_loss`, band and idle RTT percentiles (RTT 2500 ms
   in p99). Skip them when `s.overrun`; CONTRACTS says so.
4. S4 `ingest.rs:176` `since_last_sample`: two allocations per sample; use `get_mut`, allocate the run
   string only when the run changes. Put `last_tick` into `IfAcc` (arch should 6).
5. Architecture should: `tools/size-baseline.json:13` lock `tick_loop` with `tools/size-ratchet.py update`;
   stale `LinkState.up` doc in `model.rs:190` (regenerate `LinkState.ts`); `is_up(base, carrier)` reads
   carrier twice, one EINVAL comment (`link.rs`); `counters.rs:28` use `link::SYS_NET`; CONTRACTS
   `Sample.overrun` text to one line that points to `tick/limits.rs::OVERRUN_PERIODS`; named constant for the
   `2.0` in `timing.rs:32,34`; nits: doubled word `ingest.rs:288`, long doc line `overrun.rs:9`; name
   `validate.rs:20` in the `OVERRUN_PERIODS` doc.

Model: Opus (S2 and S3 change the observer rule). Kind: behaviour change (S1-S3), refactor (S4, arch).
Remaining deletion tasks from architecture review 8: delete `LinkState.rx_bytes/tx_bytes` (golden check first;
changes event schema); `tools/install-hooks.sh` (blocked: owner confirmation of lefthook vs rules-map C12);
`link::rx_packets` body uses `read_u64`.

## Done when

- [ ] Each of S1-S3 has a table row that fails on master.
- [ ] Owned files: crates/lw-core/src/analyze/ingest.rs, crates/lw-core/src/analyze/limits.rs, crates/lw-run/src/tick/**, crates/lw-sense/src/link.rs, crates/lw-sense/src/counters.rs, crates/lw-model/src/model.rs, tools/size-baseline.json, docs/CONTRACTS.md, CHANGELOG.md, tasks/0304-*.md

## How to check

`TARGET_VOLUME=lw-target-0304 scripts/ci.sh --docker`.
