---
id: 0153
title: L14: analyze knows the ISP hop per run; the host-stall mark clears only after on-time ticks (review of 90983be..6e80c0b)
status: done
priority: p0
size: m
depends:
branch: t3/task-0153-hop-per-run-stall
---

## Why

Both Opus reviewers of 90983be..6e80c0b (must-fix).

1. `analyze` keeps one `first_isp_ok` for the whole session (`analyze/engine.rs:196-198,312`,
   `analyze/stages/cross_path.rs:42,74`). The live loop (`run/tick/hop.rs`) and
   `analyze/reclassify.rs:71` forget the hop when a new run starts. Failing input: run r1, the hop
   answers; run r2 (new `env.run`), the hop never answers and both paths fail beyond the router.
   Live and `--reclassify` give `upstream_problem`; default `analyze` gives `internet_problem`
   (recorded `wan_down`) or `line_problem` (old recorded `isp_down`). One session, two answers.
2. `run/tick/overrun.rs:35` (task 0147): one on-time tick clears the stall mark, but the verdict
   comes from the debounced state (it lags `debounce_ticks`) and `verdict_since` (`run/tick.rs:78`)
   keeps the start of the stall. Failing input: `min_outage_s = 60`, `MAX_HELD_OVERRUN_TICKS` + 58
   late ticks of `RouterProblem`, then 1 on-time tick: the urgent "linkwatch outage" alert is
   sent, but 59 of the 60 s were a stalled host.
3. Should-fix in the same files: `IspHopSeen` is local to `tick_loop`, so a loop restarted by
   `supervise` (`run/mod.rs:108`) in the same run forgets the hop; the flag does not reset when
   discovery changes the hop address (`run/background.rs:103`), so a new silent hop gives
   `isp_down`. `run/tick.rs:144` allocates a `String` per path per tick in `dns_mem.entry`.
   `analyze/reclassify.rs:21` comment is not rewrapped. Stale "same rule" comments:
   `engine.rs:195`, `cross_path.rs:28-29`, `run/tick/hop.rs:5-6`.

## Done when

- [x] `analyze` decides `isp_known` for an episode from the first hop answer in that episode's
      run. An engine test with two runs (hop answers in r1, silent in r2) gives
      `upstream_problem` for r2 and fails without the fix; default and `--reclassify` agree.
- [x] The stall mark clears only after N consecutive on-time ticks (N >= `debounce_ticks`, a
      named constant in `classify/limits.rs` with its reason), and when it clears the outage
      timer used by the alert restarts. The overrun test gets the sequence above.
- [x] The hop flag survives a `tick_loop` restart in the same run and resets when the hop
      address changes; a test for each.
- [x] `dns_mem` uses `get_mut` before `entry`. Comments fixed.
- [x] No golden change expected; any change is explained with `Golden-change:`.
- [x] CHANGELOG `Unreleased`.

## How to check

`TARGET_VOLUME=lw-target-0153 scripts/ci.sh --docker` passes.
