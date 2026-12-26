---
id: 0599
title: "Report, support pack and statistics: wrong or missing words of the backlog triage (0595)"
status: todo
priority: p2
size: m
depends: 0295, 0548
branch:
---

## Why

Task 0595 checked the old follow-ups against master (b841f044). These items change text or numbers that a person reads.
The source of each box is in brackets. A box starts with a test that fails on master. Explain each golden entry.
Task 0295 (same crates) goes first; it deletes duplicated pack text.

Part 0599a is merged (the checked boxes). The open boxes have no branch.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the ticked boxes are done. The open ones are valid. This task gives the field `coverage_limits` of the API; 0537 shows it later.

## Done when

Report
- [ ] A security event is a typed note (code and arguments), so its repeater words are Ukrainian in the web UI and in the pack. Now `Report::security_events` is `Vec<String>` (`crates/lw-core/src/analyze/mod.rs:316`), with English text from `crates/lw-security/src/lib.rs:77`; readers: `analyze/stages/context.rs:341`, `lw-support-report` `asks.rs:141` and `markdown.rs:145` (0498 r1 f2, arch review C f8). Keep the stored files and the report field readable; a removed or renamed JSON field needs an owner yes.
- [ ] The web report has the coverage limits (one measured path, 30 days): an additive `coverage_limits` field in `crates/lw-core/src/analyze/export.rs` (now only `markdown.rs:138` and the pack show them). Task 0537 shows it (0403 r1 f2). Done in 0599a: the field in `analyze --json` and in the export. Open, owner: task 0537: `coverage_limits` in `ReportResponse` (`GET /api/report`, `lw-web`) with its ts-rs type.
- [x] The Markdown text of `a_suspend` (`crates/lw-core/src/analyze/attribution/candidates.rs:200`) says the same as `m.a_suspend` in `locale_en.ts` (0496).
- [x] The Markdown never says "1 more anomalies" (`crates/lw-core/src/analyze/markdown.rs:253`; the test `tests/markdown_anomalies.rs:68` pins the wrong text) (0297).
- [x] Short `not_confirmed` pieces of one polluted event are one row in the comparison, or the detail names them as one (`crates/lw-core/src/compare/cluster.rs`) (0403, from 0412 r2 f2).
- [x] `debug_assert!` that the input of `incidents::groups` is sorted; rows for a sample interval of exactly 10 s and 11 s (`MAX_SAMPLE_INTERVAL_S`, `analyze/limits.rs:53`) (0297).
- [ ] The UI text of `dropped_records` (`ev.dropped` in `locale_en.ts` and `locale_uk.ts`) names each cause: queue full, disk error or low disk space. Now it says "queue full or disk error" (0598s review r1 f7).

Support pack
- [x] The note "listed n of N" has one condition: `incident_rows.rs:118` and `i18n/ask.rs:73` have two, and an ask with only line incidents (8, 5 listed) gets no note (0533 f2).
- [x] The Ukrainian ask text says the same as the English text: a selection of the newest times (`i18n/ask.rs:161`) (0533 f3).
- [x] One `is_degraded_signal` rule serves `crates/lw-core/src/verdict/dbm.rs:29` and `pack_rules/point.rs:40` (0533 f4).
- [x] The redactor masks `Authorization: Basic :a&x` whole (point (2) of this box). At each level the whole redacted text shows no more than before. A token with `ssid`, a backslash or `&quot;` reads as before, because the mask of network names uses these parts (0262, review 0599 r3).
- [x] Points (1) and (3) of the redactor box: not done, by decision: over-masking is accepted (review 0599 r1, r2). (1) was: the wait for a credential after `Bearer` ends at a blank line or punctuation. (3) was: `bearer "token foo" = bar` keeps `bar`. Each weaker rule that was tried showed a secret.
- [ ] The redactor masks the value `x` in four spellings that it has always shown: `bearer password= x` (the key is masked as the credential), `token=Bearer. x` (the scheme word has punctuation), `bearer - x` (the dash is masked as the credential) and `bearer: ="two x"` (only the first word is masked) (`crates/lw-support-report/src/redact/paths.rs`) (found in 0599a r1).

Statistics
- [ ] The Month change compares outage counts over the same number of days, or per day. Now `previous()` in `crates/lw-session/src/stats.rs` takes the whole month before. The UI text `stats.change_outages` says which. A row with 1 outage per day and today = the 11th shows no change (0530).
- [x] A day without a summary just after UTC midnight is not `not_measured`: the summary of yesterday comes about 10 minutes after midnight (0537).
- [ ] The Statistics page says that yesterday waits for its summary: a new field of `StatsDays` (`crates/lw-session/src/stats/body.rs`) and a sentence in `locale_en.ts` and `locale_uk.ts`, shown by `stats.ts` as `stats.today` is. Until then the page shows one measured day fewer, with no reason (0599a r1 f5).
- [ ] `/api/sessions` and `/api/site` call one helper for "report number before summary.json" (`crates/lw-web/src/api/sessions.rs:98`, `site.rs:191`) (0533 f1).
- [ ] Owned files: `crates/lw-core/src/analyze/**`, `crates/lw-core/src/compare/**`, `crates/lw-core/src/verdict/dbm.rs`, `crates/lw-support-report/src/**`, `crates/lw-security/src/**`, `crates/lw-session/src/stats.rs`, `crates/lw-session/src/stats/**`, `crates/lw-web/src/api/site.rs`, `crates/lw-web/src/api/sessions.rs`, `src/web/ui/src/locale_en.ts`, `src/web/ui/src/locale_uk.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `testdata/golden/**`, `CHANGELOG.md`, `tasks/0599-*.md`

Not owned: `crates/lw-core/src/analyze/ingest.rs`, and `facts.rs` and `i18n.rs` of `lw-support-report` (task 0548).
- [ ] The headlines `upstream` and `line` do not say "All paths reached the router" when the router layer of a path was not measured (`gateway_silent`): another text, the same verdict (`crates/lw-core/src/verdict/mod.rs`) (0295 r1 F4).
- [x] The daily summary uses the tie rule of `availability::lowest_path` (Wi-Fi wins): `crates/lw-run/src/summary.rs:75` stores no role, so it needs the role (0295 r1).
- [x] `crates/lw-run/src/host_push/locale.rs` reads the catalogue with `lw_core::locale`, not with its own parser (0295 report; the same box is in task 0529: tick both).
- [ ] The ticket text keeps its evidence and at least one incident row with 5 points: shorten `sb_gateway_silent_points`, and give one merged line each to `sb_one_path` and `sb_isp_hop_unknown` (`crates/lw-support-report/src/findings.rs:134`). The test uses real bundle keys (`outage-<date>T<time>Z`) and names of 11 characters or more, in EN and UK (0295 r2 R2-1).
- [ ] The Ukrainian words for a silent router are true for 0 answers too (`src/web/ui/src/locale_uk.ts:460`, `:1123`): "роутер не відповів на достатню кількість запитів" (0295 r2 R2-2).
- [x] The method line of a pack with different tick times does not claim the smallest tick for all sessions: "every 1.0 s or slower" (`crates/lw-support-report/src/i18n.rs:138`; the file has 498 of 500 lines, so split it first) (0548 r1 f3).
- [x] `docs/SUPPORT-REPORT-DESIGN.md:43-45` names the unknown clock state at `medium` (0548 r1 f4).
- [ ] From 0529: `docs/LIMITS.md` says that a host condition that clears while the service is down gets no "cleared" push.

## How to check

The checks of AGENTS.md "Verifying". Then `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh`. Explain each golden entry (ADR 0003).
