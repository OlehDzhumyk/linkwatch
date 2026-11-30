---
id: 0146
title: L11: a silent ISP hop still gives line_problem without --reclassify (review of f7b6fa5..90983be)
status: done
priority: p0
size: s
depends: 
branch: t3/isp-hop-known-per-run
---

## Why

ADR 0009 says `line_problem` needs the ISP hop seen down, and a hop that never answered gives
`upstream_problem`. Only `--reclassify` obeys it. The live loop and the default analysis still
name the line without evidence:

- `run/tick.rs:145` and `:183` pass `isp.is_some()` as `isp_known`. A hop set in the config
  (`targets.isp_hop`) is "known" from the first tick, even when it never answers echo. Every
  WAN failure then has the state `isp_down` (`classify::instant_state`), the live verdict is
  `line_problem`, and the alert, advisor and live hero say "the line is down".
- `analyze` trusts the stored state. `cross_path::analyze` computes `isp_known` from
  `first_isp_ok`, but `classify::verdict` returns `LineProblem` for any `IspDown` before it
  looks at `isp_known`. Stored `isp_down` episodes before the hop first answered stay
  `line_problem` in the web report, the Markdown and the support pack (which then asks the ISP
  to check the access line).
- `analyze/reclassify.rs:73` keeps `isp_known` across runs; the live loop starts each run
  without it.

Failing input, in the repository: `testdata/golden/synthetic-dual-path`. All 40 samples have
`"isp":{"ok":false}` and `"state":"isp_down"`; the hop never answered. `expect.json` says
`line_problem` (headline `line`), `expect-reclassified.json` says `upstream_problem`: one
session, two answers.

Files: `src/run/tick.rs`, `src/classify.rs`, `src/classify/tests.rs`,
`src/analyze/stages/cross_path.rs` (or `src/analyze/engine.rs`), `src/analyze/reclassify.rs`,
`testdata/golden/synthetic-dual-path/expect.json`, `snapshot.json`, `CHANGELOG.md`.
Do not touch `src/run/tick/overrun.rs` (task 0147).

## Done when

- [x] "ISP hop known" means "the hop answered echo in this run" on every path: the live loop
      keeps a per-run flag set by the first `s.isp.ok` (like `gw_seen`), and passes it to
      `instant_state` and `classify::verdict`. A configured hop that never answered gives
      `wan_down` and `upstream_problem` live.
- [x] `analyze` without `--reclassify` treats a stored `isp_down` episode that starts before
      `first_isp_ok` (or with no `first_isp_ok`) as `wan_down` for its cause and its shown
      state, so the support pack row does not say `isp_down` either.
- [x] `Reclassifier` resets `isp_known` when a new run starts, as the live loop does.
- [x] A test at the lowest layer fails without the fix: two paths `IspDown` with the hop never
      answered give `UpstreamProblem` (cross_path or engine test), and a live-loop test with a
      configured silent hop gives `WanDown`.
- [x] `synthetic-dual-path/expect.json` and `snapshot.json` change to `upstream_problem`; the
      commit has `Golden-change:` and explains each entry. `expect.json` and
      `expect-reclassified.json` agree on the cause. `synthetic-three-paths` (hop answered) does
      not change.
- [x] CHANGELOG `Unreleased` names the fix.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes.
