---
id: 0154
title: L15: headline and ISP ask after 0150 name a layer the evidence does not support (review of 90983be..6e80c0b)
status: done
priority: p0
size: m
depends:
branch: t3/headline-isp-ask-located-layer
---

## Why

Both Opus reviewers of 90983be..6e80c0b (must-fix).

1. `verdict/mod.rs:338-342` (task 0150 item 2) drops the `upstream_problem` votes when any
   `line_problem` or `internet_problem` episode is counted. That also changes the vote against
   layers inside the router. Failing inputs: 3 upstream + 1 internet + 2 router gives
   `router_problem` (was `upstream_problem`); 10 upstream + 1 line + 4 router gives
   `router_problem`; 20 upstream + 1 short internet gives `internet_problem`.
2. `support_report/mod.rs:626-628`: `line_proven` is true for the whole pack when any
   `line_problem` incident exists, but the ask quotes the first 5 of `isp_timestamps`
   (`incident_rows.rs:45`), which mix line, internet and upstream episodes. Failing input:
   5 upstream then 1 line: the ask says "inspect access line ... at listed timestamps" and lists
   only upstream stamps. Also (`mod.rs:640-649`) the access-line ask fires on `internet_problem`
   incidents, where the hop answered.
3. Should-fix: the "beyond the router" set is written in three places
   (`verdict/mod.rs:340`, `incident_rows.rs:45`, string keys at `incident_rows.rs:88-89`). The
   new headline rule is pinned inside the unrelated test `mixed_loses_a_tie_to_a_concrete_layer`.

## Decision (coordinator, 2026-11-30; owner may override)

Headline: pick the winner with the `upstream_problem` votes counted, as before 0150. Only when the
winner is `upstream_problem` and located beyond-router episodes (line + internet) are at least
`LOCATED_SHARE_MIN` of all beyond-router episodes (line + internet + upstream), the headline names
the located layer with the most votes. `LOCATED_SHARE_MIN` = 1/3, a named constant in `limits`
with its reason (one short located episode must not speak for many unlocated ones).

## Done when

- [x] The rule above in `verdict/mod.rs`, the ADR 0009 addendum rewritten to match, and a
      separate test named for the rule with the three failing inputs above plus a case where the
      located share passes (3 upstream + 2 line gives `line_problem`).
- [x] The ISP ask quotes only line timestamps when it names the access line; other stamps use the
      neutral "beyond the router" text. `internet_problem` incidents do not trigger the
      access-line ask. A support-pack test for the 5-upstream-then-1-line input fails without
      the fix. EN and natural Ukrainian.
- [x] `Verdict::is_beyond_router()` / `Verdict::locates_beyond_router()` in lw-model replace the
      three copies; no string keys for verdicts.
- [x] Golden changes, if any, explained with `Golden-change:`. CHANGELOG `Unreleased`.

## How to check

`TARGET_VOLUME=lw-target-0154 scripts/ci.sh --docker` passes.
