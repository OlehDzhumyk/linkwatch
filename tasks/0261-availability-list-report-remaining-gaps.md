---
id: 0261
title: R6: the session list and the report still differ for host incidents, restarted sessions and paths with no link (after 0192)
status: todo
priority: p2
size: m
depends: 0192
branch:
---

## Why

Found by the 0192 worker. After 0192 the live loop writes `availability_pct` with the report's
rule (every bad tick counts, lowest path), but three cases still give two numbers:

1. Measuring-host incidents: the report leaves their ticks out; only the analyzer finds them, so
   the live loop counts them as downtime. No test.
2. Restarted sessions: `summary.json` covers only the last run; the report covers the whole
   session. No test.
3. A configured path with no link: `worstIface` in `src/web/ui/src/report.ts` takes the lowest of
   all paths, also paths with 0 ticks, so the web report can show 0.00 % while the list and the
   support pack show the measured path. Seen in the code, not run.

Also: the "path had link" condition and the percentage formula are now in `lw-run` and `lw-core`
(the 0192 tests compare them); one place is better.

Items 1 and 2 need an owner decision: may the stored number come from a full analysis of the
session at close (time and memory on the measuring host), or does the list read the report when
one exists?

Model: Sonnet. Kind: behaviour change.

## Done when

- [ ] Item 3: the web report skips paths with 0 ticks, as the support pack does; a UI test fails on master.
- [ ] Items 1 and 2: the owner's rule is written in a doc line, and a test per case compares the two surfaces.
- [ ] One function holds the availability rule; `lw-run` calls it.
- [ ] From 0319 (architecture review of 0300, RELEASE-1.0 A5): the JSON API, the Markdown and the
      web report rows of a one-path layer episode (`Episode::is_one_path_layer`) show the router
      caveat (`Episode::one_path` is `#[serde(skip)]` today); `compare::one_path::reconcile` gives
      the same cause in the web and CLI report as in the support pack, or the difference is listed
      in R4 (0313). A behaviour change: Golden-change trailer if a snapshot changes.
- [ ] Owned files: src/web/ui/src/**, src/web/ui/dist/**, crates/lw-run/src/summary.rs, crates/lw-run/src/summary/**, crates/lw-core/src/analyze/**, crates/lw-core/src/compare/**, crates/lw-web/src/**, crates/lw-support-report/src/**, testdata/golden/**, CHANGELOG.md, tasks/0261-*.md

## How to check

Device CI (task 0248).
