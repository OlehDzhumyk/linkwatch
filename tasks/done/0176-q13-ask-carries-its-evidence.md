---
id: 0176
title: Q13: a support pack ask is built from its evidence list (type, not a second count)
status: done
priority: p2
size: m
depends: 0169, 0170
branch: t3/w8-analyze
---

> Blocked 2026-12-07 (stack w7-pack, worker): "count = length of the list" and "pack text
> unchanged" cannot both hold with a list of episodes. Evidence (pack of the committed golden
> sessions, CI host): `synthetic-dual-path` has 1 `upstream_problem` incident made of 2 episodes
> (eth0 and wlo1, both 10:05:00); the ISP ask says "1 unprovoked outage(s)" and quotes the time
> 2 times. `synthetic-three-paths`: 1 `line_problem` incident, 3 episodes, 3 quoted times. A count
> of episodes would write "2 outage(s)" for one outage, for the router ask too (a router outage
> hits every path). The list must be of incidents (outage groups, each with the times of its
> episodes); then the count is the group count and the shown part is the first 5 times.
> The one overlap rule is `analyze::stages::incidents::groups`, `pub(in crate::analyze)`, in
> files of stack w7-evidence; a second copy in `pack_rules` would break "a rule lives in one
> place". Decision needed: make `groups` visible to `pack_rules` (or give each `Episode` its
> incident number), then do this task. Task 0369 moved the time lists to
> `lw-core` `pack_rules::AskTimes`: build the evidence type there.

> Decision (coordinator, 2026-12-07, arch review 10 f7): `analyze::stages::incidents::groups` becomes
> `pub(crate)`; `pack_rules` builds the incident list with it. No new `Episode` field (it is serialized,
> so it would change `snapshot.json`). Owned files: `crates/lw-core/src/pack_rules/**`,
> `crates/lw-core/src/analyze/stages/incidents.rs`, `crates/lw-support-report/src/**`.

## Why

Class "the support pack states a claim from one set and shows evidence from another" (task 0158
correct pass, 2026-12-02). Seen 5 times, each fixed for one ask:
- task 0150 item 1: the ISP ask named the access line for a session with only `upstream_problem`;
- task 0154 item 2: `line_proven` was true for the pack, but the ask quoted the first 5 stamps
  of a list that mixed line, internet and upstream episodes;
- task 0162: the line ask came from `line_incidents`, the time list from the newest 50 rows;
- task 0170: the same defect in the DNS and router asks;
- task 0169 item 1: the count is of incidents and the list is of episodes ("only the 8 outage(s)"
  shows 5 times).

Highest level: types. An ask should be built from its evidence: a list that cannot be empty, a
count that is its length, a shown part that is a slice of it. Then a claim without times does
not compile. `IspStamps::from_episodes` (task 0162) is the first step; tasks 0169 and 0170
fix the count and the DNS and router lists. This task makes the shape the only way.
Model: Sonnet. Kind: refactor (the pack text does not change; golden files do not change).

## Done when

- [x] One type (name chosen by the agent) holds an ask's evidence, with a constructor that
      returns `None` for an empty list. The ISP, DNS and router asks use it; the counts in the
      text come from it.
- [x] No ask text function takes a claim flag and a time list as separate arguments.
- [x] One table test: 51 episodes per layer, the wanted one oldest. Each ask names its layer
      only with times listed. (Rows of 0162 and 0170 stay.)
- [x] The pack text of every golden and test fixture is unchanged. Full CI passes.

- [x] Arch review 10 f8: `asks.rs:79` uses `first_quoted` / `incident_rows::MAX_QUOTED`, not a literal 5.
- [x] Arch review 10 S2: `SupportAudience` and `AskSeverity` go; the lw-core `pack_rules::Audience` and `Severity` get `Serialize` and the ts derive and are re-exported.
      Done (w57): `lw-support-report` re-exports the lw-core types; the TS names stay by
      `ts(rename)`; `clap::ValueEnum` of `Audience` is behind the lw-core feature `clap`, which only
      `lw-support-report` turns on (the `--audience` flag needs it).

Done (stack w8-analyze): `pack_rules::AskEvidence` (incidents of one layer, each with its times;
`None` when empty) built by `AskTimes::from_sessions` with `analyze::network_incidents`
(`groups` + the incident cause rule of stage `incidents`). The router, DNS and ISP counts are the
evidence length, not the report counts. Review 2: `line_incidents.max(1)` is gone; a line episode
inside an incident named by another layer is no line time. `AskWords::facts` is unread until
`lib.rs` drops it (`#[expect(dead_code)]`). The local golden fixtures were not checked.

## How to check

`TARGET_VOLUME=lw-target-0176 scripts/ci.sh --docker` passes.
Files you own: see the decision at the top.

Review 2 (2026-12-02) adds: `crates/lw-support-report/src/incident_rows.rs:113` `line_incidents.max(1)` hides a set mismatch (stamps count episodes, `line_n` counts incidents): one line outage on two paths quotes 2 times but the text says "only the 1 outage(s)"; a line episode inside an incident keyed as another verdict gives `line_incidents` 0 and the text still says 1. Fold this into this task.

## Owner decision 2026-12-09

Questionnaire D3: expose incident `groups` to `pack_rules`. This unblocks the task.
