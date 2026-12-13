---
id: 0261
title: R6: the session list and the report still differ for host incidents, restarted sessions and paths with no link (after 0192)
status: done
priority: p2
size: m
depends: 0192
branch: t3/w77-0261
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

- [x] Item 3: the web report skips paths with 0 ticks, as the support pack does; a UI test fails on master.
- [x] Items 1 and 2: the owner's rule is written in a doc line, and a test per case compares the two surfaces.
- [x] One function holds the availability rule; `lw-run` calls it.
- [x] From 0319 (architecture review of 0300, RELEASE-1.0 A5): the JSON API, the Markdown and the
      web report rows of a one-path layer episode (`Episode::is_one_path_layer`) show the router
      caveat (`Episode::one_path` is `#[serde(skip)]` today); `compare::one_path::reconcile` gives
      the same cause in the web and CLI report as in the support pack, or the difference is listed
      in R4 (0313). A behaviour change: Golden-change trailer if a snapshot changes.
      Evidence (2026-12-13): Markdown and pack rows: Decisions above; web report: `ReportEpisode.one_path_layer` and tests/report_paths.mjs (w87); reconcile: test module `one_path_rows` (crates/lw-core/src/analyze/tests/one_path_rows.rs and crates/lw-support-report/src/tests/one_path_rows.rs); the difference is listed in R4: docs/LIMITS.md:13.
- [x] Owned files: src/web/ui/src/**, src/web/ui/dist/**, crates/lw-run/src/summary.rs, crates/lw-run/src/summary/**, crates/lw-core/src/analyze/**, crates/lw-core/src/compare/**, crates/lw-web/src/**, crates/lw-support-report/src/**, testdata/golden/**, CHANGELOG.md, tasks/0261-*.md
      Evidence (2026-12-13): a file list, not a check.

## Decisions

- Owner rule 2026-12-08: the Sessions list reads the report when one exists. "Exists" = the web
  built the report of that session in this process (`/api/report`), and the stream files are
  unchanged since (`report_cache::all_stream_files_stamp`). `lw-web` `index.rs` keeps the number
  (at most 64, `MAX_REPORT_NUMBERS`); else the list falls back to `summary.json`. The running
  session is not noted: its files change every second. Rule line: docs/ARCHITECTURE.md §3.2.
- The rule is `lw_core::analyze::availability` (`PathTicks`, `path_pct`, `lowest`,
  `lowest_path`, `session_pct`); the report stage, `lw-run` `summary.rs`, the pack point row and
  the web list call it. `summary.json` writes null without a measured path (0297 item 1).
- One-path caveat: the Markdown outage row and the pack incident row (`detail`, first, EN and UK)
  of `Episode::is_one_path_layer`. No new API field (the pack row type is unchanged).
- `reconcile`: the CLI report (`linkwatch analyze`) and the pack of the same one session give
  the same cause and caveat (test `one_path_rows`). A pack of two or more sessions on one network
  corrects a one-path cause with a concurrent session; a one-session report cannot. That
  difference needs a row in R4 (`docs/LIMITS.md`), which this branch does not own (follow-up).

### 0261 UI (done on t3/w87-ui)

- Item 3: `worstIface` in `src/web/ui/src/report.ts` skips paths with 0 ticks (UI test that fails
  on master).
- The JSON API field of `Episode::one_path` (regenerates `src/web/ui/src/api/Episode.ts`), its
  router caveat in the web report row, and `dist`.
- The doc line of `SessionEntry::availability_pct` (`lw-web` `api/sessions.rs`, now a plain
  comment) says the report's number; it regenerates `src/web/ui/src/api/SessionEntry.ts`.
- Done (w87): the field is `ReportEpisode.one_path_layer` (`lw-web`, from `Episode::is_one_path_layer`),
  not a serialized `Episode::one_path`: the lw-core report JSON and the golden files do not change.
  The row shows the words of `hero.one_path`. With no measured path the tile shows "–". Tests:
  `src/web/ui/test/report_paths.mjs`, `lw-web` `report_episodes_carry_the_one_path_layer_of_the_core_rule`.
  The 0319 box stays open for the R4 row (Follow-ups).

## Follow-ups

- R4 row in `docs/LIMITS.md`: "The report of one session does not use a concurrent session. The
  support pack or comparison of two or more sessions on one network can correct the cause of a
  one-path outage; `linkwatch analyze` of one session keeps the layer with the router caveat."
- The site plan (`lw-web` `api/site.rs`, `/api/plan`) still reads `summary.json`; give it the
  report number by `index::report_numbers` too (needs `api/site.rs`, `api/tests/site.rs`).

## How to check

Device CI (task 0248).
