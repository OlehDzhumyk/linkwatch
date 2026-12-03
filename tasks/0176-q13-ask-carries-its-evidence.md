---
id: 0176
title: Q13: a support pack ask is built from its evidence list (type, not a second count)
status: todo
priority: p2
size: m
depends: 0169, 0170
branch:
---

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

- [ ] One type (name chosen by the agent) holds an ask's evidence, with a constructor that
      returns `None` for an empty list. The ISP, DNS and router asks use it; the counts in the
      text come from it.
- [ ] No ask text function takes a claim flag and a time list as separate arguments.
- [ ] One table test: 51 episodes per layer, the wanted one oldest. Each ask names its layer
      only with times listed. (Rows of 0162 and 0170 stay.)
- [ ] The pack text of every golden and test fixture is unchanged. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0176 scripts/ci.sh --docker` passes.
Files you own: `crates/lw-support-report/src/**`, `tasks/0176-*.md`.

Review 2 (2026-12-02) adds: `crates/lw-support-report/src/incident_rows.rs:113` `line_incidents.max(1)` hides a set mismatch (stamps count episodes, `line_n` counts incidents): one line outage on two paths quotes 2 times but the text says "only the 1 outage(s)"; a line episode inside an incident keyed as another verdict gives `line_incidents` 0 and the text still says 1. Fold this into this task.
