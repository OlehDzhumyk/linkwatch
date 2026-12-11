---
id: 0470
title: Time without link counts as not measured, with a coverage line (owner 2026-12-09)
status: done
priority: p1
size: m
depends:
branch: t3/w88-0470
---

## Why

Owner questionnaire 2026-12-09: on the lab, Ethernet had about 4 h with no link and the availability still showed 99.999%. Owner choice: time with no link is "not measured", not up and not down. Availability is computed over measured time only, and a coverage line says how much time was measured and why the rest was not (no link, gaps).
This changes report output (Markdown, web UI, support pack): needs a short spec with the owner's yes before the brief. Analyzer frozen: no new Verdict or Attribution.

**Spec: [docs/design/not-measured-time.md](../../docs/design/not-measured-time.md)** (approved by the coordinator under the owner's
2026-12-10 overnight mandate; owner may revert). Main finding: availability already leaves no-link
time out; the defect is that no surface shows the coverage. Model: Opus (report format, golden diff).

## Done when

- [x] Spec: docs/design/not-measured-time.md (coordinator approval under the 2026-12-10 mandate).
- [x] The lab case test fails on the base first (spec section 10 item 3).
- [x] Availability excludes no-link, no-result, observer and no-data time; `f_coverage` and `IfaceReport.coverage` per path (spec sections 2 to 4, 6).
- [x] Every surface of spec section 5: Markdown, web report and session list, run and daily summary, support pack EN and UK; `locale_en.ts`, `locale_uk.ts`; bindings and `dist`; CHANGELOG.
- [x] Golden diff only as spec section 7, explained entry by entry (`Golden-change:`).

## Decisions

- Coordinator, round 1 review f2 (the analyzer is frozen): A tick with no probe result (`unknown`) still counts in the hour rows, band rows and episodes. The classifier gives no `Unknown` tick today, so no real data has one. A rule for it waits for the analyzer to unfreeze. Also in docs/design/not-measured-time.md section 2 item 3.
- Round 1 review f1: the session list takes the measured share from the same source as its availability (the report when the web built it, else `summary.json`).

## How to check

Full CI on the CI host; local golden check; a fixture with a long no-link stretch shows the coverage line.
Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/coverage.rs`, `crates/lw-core/src/analyze/{coverage,mod,accs,detect,markdown,limits}.rs`, `crates/lw-core/src/analyze/ingest/record.rs`, `crates/lw-core/src/analyze/stages/iface_report.rs`, `crates/lw-core/src/pack_rules/{faults,limits}.rs`, `crates/lw-run/src/summary.rs`, `crates/lw-run/src/summary/tests.rs`, `crates/lw-model/src/daily_summary.rs`, `crates/lw-session/src/daily.rs`, `crates/lw-web/src/api/{report_types,sessions}.rs`, `crates/lw-support-report/src/{points,facts,i18n}.rs`, `crates/lw-support-report/src/render/tables.rs`, `src/web/ui/src/{report,sessions,locale_en,locale_uk}.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `testdata/golden/*/snapshot*.json`, `testdata/golden/synthetic-router-reboot/pack-hashes.txt`, `testdata/compat/api-fields.txt`, `testdata/compat/daily-v2-coverage.json`, `crates/lw-session/src/stats.rs` (only if 0429 is on master first), `CHANGELOG.md`, `tasks/done/0470-no-link-not-measured.md`. Also needed by the spec (worker 0470, in the report): `crates/lw-core/src/analyze/{ingest,engine,availability}.rs`, `crates/lw-core/src/pack_rules.rs`, `crates/lw-web/src/api/report.rs`, `crates/lw-support-report/src/render.rs`. Round 2 (review f1, f3, f2): `crates/lw-web/src/api/index.rs` (the report numbers of the session list), `crates/lw-web/src/api/tests/sessions.rs`, `crates/lw-run/src/summary/path_time.rs`, `docs/design/not-measured-time.md`.
