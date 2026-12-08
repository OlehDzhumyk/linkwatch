---
id: 0326
title: Continuous mode: old session data is deleted by age or by a storage budget
status: doing
priority: p1
size: m
depends:
branch: t3/w27-0326
---

## Why

Owner decision O3 (2026-12-06): linkwatch must run all the time and watch for incidents
passively, not only for a session of some days. Then a session has no end, and its files and the
analysis memory grow without a limit (the Pi limit is 256 MB, ROADMAP §9). The owner wants a
retention period for deletion, or a window by available memory.

Scenarios:
1. A configured age (for example 30 days): day files older than it are deleted; the report and
   the incident list say from which day the data starts.
2. A storage budget (bytes, or a share of the free disk): the oldest day files go first, and
   never the current day.
3. The analysis of a long-running session reads only the kept window, so its memory stays
   bounded (with 0238, or by the window alone; the design note decides).
4. No retention configured: today's behaviour, unchanged (golden files unchanged).

Open design points (write them as an ADR before code): age or budget or both; per session or
for the whole data dir; what happens to incidents that start before the window; whether
compressed files count at their compressed size; the config keys (adding only, C4).

Model: Opus (design choice, data loss risk). Kind: feature, 1.0 scope (owner O3).

## Done when

- [ ] An ADR fixes the retention rule and the config keys.
- [ ] Tests: age, budget, never the current day, no retention = no deletion; a long synthetic
      session keeps memory under the stated bound.
- [ ] The report names the start of the kept data; CHANGELOG; R4 list updated.
- [ ] (design 0417, 2026-12-08) Daily summaries (availability, outages, blame, worst hours per day) are written and outlive the day files, so the statistics view (0429) covers months; the ADR fixes their format (additive).
- [ ] (design 0417 section 4.1) `crates/lw-config/src/config.rs` is append-only while wave A runs (0420 adds a key): add keys at the end, move no line.
- [ ] (design 0417) The ADR also fixes the evidence bundle budget and retention (0427): bundles count in the budget and outlive day files.
- [ ] Owned files: crates/lw-store/src/**, crates/lw-config/src/**, crates/lw-session/src/**, docs/adr/**, docs/CONTRACTS.md, CHANGELOG.md, tasks/0326-*.md

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI with `ak merge`.

## Step 2 code plan (from ADR 0013, 2026-12-08)

Design: [ADR 0013](../docs/adr/0013-continuous-mode-retention-and-daily-summaries.md). Three
rounds, one branch each, in this order. Each round adds files; shared files are append-only
(design 0417 4.1). No golden file changes in any round (retention off = today).

Round 2a: config keys and the retention pass (store). Size m.
- New `crates/lw-model/src/retention_cfg.rs` (`Retention`, D1); one field appended to
  `crates/lw-model/src/storage_cfg.rs`; one `mod`/`pub use` line in the lw-model root.
- New `crates/lw-store/src/retention/{mod.rs,plan.rs,protect.rs}`: `plan` is pure (file list,
  lengths, clock, open incidents in -> list of deletions out); `mod.rs` runs it on a blocking task
  from `Writer::maintain` (hourly, at open, on low free space). `limits.rs`: `RETENTION_EVERY`,
  `RETENTION_JUMP_HOLD`, `PROTECT_OPEN_MAX_DAYS`, `RETENTION_MIN_BYTES`. `lib.rs` (477 lines):
  one `mod` line only. `writer.rs` (443): one call, or extract first.
- `EventKind::RetentionDeleted` appended last; compat entry in `testdata/compat/session-fields.txt`.
- Config validation in lw-config (appended check), `check` item for `max_bytes` too small.
- Tests (table in `retention/plan.rs`, each fails on master by not deleting or by deleting too
  much): age; budget at compressed length; today, yesterday, future day and the writer's day
  never deleted; claimed file skipped; open incident days kept up to 3; whole day of all streams;
  oldest day over two sessions; forward clock step holds age deletion, budget still works; back
  step deletes nothing more; retention off deletes nothing (also with low free space); budget
  below one day keeps protected days and reports over budget. One writer test with a temp dir.

Round 2b: analysis window and the start of kept data. Size m. After 2a.
- `crates/lw-session/src/window.rs` (new): `LoadOpts::from_day` (appended field), window of D5;
  `LiveSession` rebuild at day change (drop, then build), last report served as old.
- D4: the kept-data start enters the analysis as a named gap (existing `MonitorGap`, ADR 0011);
  `kept_from` report field (ts-rs binding regenerated), `f_data_kept_from` and
  `f_retention_over_budget` `Msg` codes in EN and UK (Markdown, support pack, web locale files).
- Tests: an episode bad at the first kept tick gets `blinded` timing/monitor_gap and medium
  confidence; `kept_from` absent without a cut; the perf test with a synthetic 60-day session in
  continuous mode stays within 96 MB VmHWM above base (`perf_tests.rs`, ignored test, ROADMAP §9
  gets the number); R4 item in `docs/LIMITS.md` and its report test (30-day line not shown in
  continuous mode, the kept-from line instead).

Round 2c: daily summaries. Size m. After 2b (uses the one-day window load).
- New `crates/lw-model/src/daily_summary.rs` (v1 type, D6), reader through `stored_line::readable`.
- New `crates/lw-session/src/daily.rs`: build one day from the existing report; writer task in
  lw-run (new file `crates/lw-run/src/daily_task.rs`, one spawn line appended in `lib.rs`).
- Tests: a 3-day synthetic session gives 3 files with the expected availability and outages; an
  outage across midnight has `cut_at_end`; a day with a gap has `complete = false`; a v2 file is
  skipped and counted; a frozen v1 file (new `testdata/compat/daily-v1.json`) loads.
- Docs per round: CHANGELOG `Unreleased`, CONTRACTS.md (daily summary format next to "Session
  format"), `docs/CONFIG.md` or the example config for `[storage.retention]`.

Files beyond "Owned files" above that the rounds need (coordinator: add them to the briefs):
`crates/lw-model/src/{retention_cfg.rs,storage_cfg.rs,daily_summary.rs}` and the lw-model root
(append), `crates/lw-model/src/model.rs` (one `EventKind` variant last), `crates/lw-run/src/daily_task.rs`
and `crates/lw-run/src/lib.rs` (one line), `crates/lw-core/src/analyze/**` only if the named gap
of D4 cannot be passed in through existing inputs (check first; analyzer frozen, no new value),
`src/web/ui/src/locale_{en,uk}.ts` and the web report view (UI chain, design 0417 4.1 rule 3),
`docs/LIMITS.md`, `docs/ROADMAP.md`, `testdata/compat/**`.
