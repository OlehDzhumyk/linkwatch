---
id: 0326
title: Continuous mode: old session data is deleted by age or by a storage budget
status: done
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

- [x] An ADR fixes the retention rule and the config keys.
      Evidence (2026-12-13): docs/adr/0013-continuous-mode-retention-and-daily-summaries.md (29730534).
- [x] Tests: age, budget, never the current day, no retention = no deletion; a long synthetic
      session keeps memory under the stated bound.
      Evidence (2026-12-13): crates/lw-store/src/retention/plan_tests.rs (`the_plan_table`) and pass_tests.rs; memory bound: `sixty_day_continuous_session_window_memory`, crates/lw-session/src/analysis_tests/perf_tests.rs:441 (ignored perf test, 96 MB bound).
- [x] The report names the start of the kept data; CHANGELOG; R4 list updated.
      Evidence (2026-12-13): CHANGELOG.md `Unreleased` (kept-data start, line 121 onward); docs/LIMITS.md:18 (R4 row); `f_data_kept_from` in crates/lw-session/src/kept.rs; docs/ROADMAP.md:18 (memory).
- [x] (design 0417, 2026-12-08) Daily summaries (availability, outages, blame, worst hours per day) are written and outlive the day files, so the statistics view (0429) covers months; the ADR fixes their format (additive).
      Evidence (2026-12-13): crates/lw-model/src/daily_summary.rs, crates/lw-session/src/daily.rs, crates/lw-run/src/daily_task.rs (2217a928); ADR 0013 D6.
- [x] (design 0417 section 4.1) `crates/lw-config/src/config.rs` is append-only while wave A runs (0420 adds a key): add keys at the end, move no line.
      Evidence (2026-12-13): no 0326 commit touches crates/lw-config/src/config.rs (`git log --grep=0326` on that file is empty); the keys are in crates/lw-model/src/retention_cfg.rs.
- [x] (design 0417) The ADR also fixes the evidence bundle budget and retention (0427): bundles count in the budget and outlive day files.
      Evidence (2026-12-13): docs/adr/0013-continuous-mode-retention-and-daily-summaries.md:58 (`bundle_share_pct`); crates/lw-store/src/retention/bundles.rs and bundles_tests.rs.
- [x] Owned files: crates/lw-store/src/**, crates/lw-config/src/**, crates/lw-session/src/**, docs/adr/**, docs/CONTRACTS.md, CHANGELOG.md, tasks/0326-*.md
      Evidence (2026-12-13): a file list, not a check.

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI with `ak merge`.

## Step 2 code plan (from ADR 0013, 2026-12-08; r1 review applied)

Design: [ADR 0013](../../docs/adr/0013-continuous-mode-retention-and-daily-summaries.md). Four
rounds, one branch each, in this order. Each round adds files; shared files are append-only
(design 0417 4.1). No golden file changes in any round (retention off = today).

Round 2a: config keys and the retention pass for day files (store). Size m. No bundles: the
pass sees no bundle files until round 2d.
- First step (before any constant): measure with `store::synth` (2 days, 2 paths, 1 s, every
  stream incl. the 0421, 0422, 0425 lines when merged; else their stated sizes as synthetic
  padding lines) the plain and gzipped size of one day. Fix `RETENTION_MIN_BYTES` and
  `GZ_RATIO_EST` from it (ADR D1 rule 3); the numbers go into the doc comments and ROADMAP §9.
- New `crates/lw-model/src/retention_cfg.rs` (`Retention`, D1); one field appended to
  `crates/lw-model/src/storage_cfg.rs`; one `mod`/`pub use` line in the lw-model root.
- New `crates/lw-store/src/retention/{mod.rs,plan.rs,protect.rs,clock_state.rs,state_file.rs}`:
  `plan` is pure (file list taken in `prepare` before the first record, lengths, reference day,
  clock state, cap count, open-incident onset in -> list of deletions out); `clock_state.rs`
  holds the four states of ADR D3 guard 2, the `ntp_adjtime` read (modes 0) behind a `Hooks`
  function and the step check against CLOCK_BOOTTIME (`lw_sense::clock::boot_ns`);
  `state_file.rs` reads and writes `<data_dir>/.retention-state.json` (guard 3); `mod.rs` runs
  the pass on a blocking task from `Writer::maintain` (hourly, at open, on low free space). In
  2a the stable-mode age job runs on that blocking task too (no queue handle yet; 2b wires it).
  `limits.rs`: `RETENTION_EVERY`, `RETENTION_JUMP_HOLD`, `STABLE_SYNC`, `AGE_DAYS_PER_DAY`,
  `AGE_BATCH_DAYS`, `AHEAD_PROTECT`, `PROTECT_OPEN_MAX_DAYS`, `FREE_MARGIN_BYTES`, `RETENTION_MIN_BYTES`,
  `GZ_RATIO_EST`.
  `lib.rs` (477 lines): one `mod` line only. `writer.rs` (443): one call, or extract first.
- Open incidents: `open` (or `open_with`) gets a `tokio::sync::watch::Receiver<Option<DateTime<Utc>>>`
  (appended argument in a new `OpenOpts`, or a `Hooks` field); lw-run owns the sender and sets it
  in the tick loop from `VerdictTrack::outage_since` (`crates/lw-run/src/tick/verdict_track.rs`),
  cleared after the outage ends plus the bundle delay. Files: one new
  `crates/lw-run/src/tick/open_incident.rs`, one call line in `crates/lw-run/src/tick.rs`, one
  line where the store is opened (`crates/lw-run/src/session_run.rs`).
- `EventKind::Retention` (deletions and clock state, ADR D3 rule 7 and guard 5) appended last in
  `crates/lw-model/src/model.rs`; compat entry in `testdata/compat/session-fields.txt`. The
  `check` line shows the clock state and `age_backlog_days`.
- Packaged defaults (owner Q2, ADR 0013): `packaging/linkwatch.toml` gets `[storage.retention]`
  `max_age_days = 30` and `max_bytes = 1073741824` (1 GiB) for new installs; the code default
  stays off. Add `packaging/linkwatch.toml` to the 2a brief (not owned by step 1).
- Config validation in lw-config (appended check). The `check` item for `max_bytes` too small:
  new `crates/lw-check/src/retention.rs` plus one `mod` line in `crates/lw-check/src/lib.rs`
  (`host.rs` belongs to 0422).
- Tests (table in `retention/plan.rs`, each fails on master by not deleting or by deleting too
  much): age; budget at compressed length; plain current day counted at `GZ_RATIO_EST` (a pass
  at 23:00 does not delete a day that the gzip frees); today, yesterday, future day and the
  writer's day never deleted; claimed file skipped; open incident days kept up to 3; whole day
  of all streams; oldest day over two sessions; clock wrong forward at open: reference day =
  newest day file + 1 from the list taken before the `Start` record, nothing more deleted;
  clock unsynced (STA_UNSYNC, TIME_ERROR, call fails): no age deletion, budget still works, the
  event and `check` say "clock not in sync since T"; `suspect`: at most 2 age days per 24 h,
  budget and free space not limited; `stable` (24 h synced): no day cap, 10 days per job;
  forward step while synced: `hold` 24 h, the event says "until T"; step at the change
  unsynced -> synced: no hold (correction), state `suspect`; restart during a hold (same
  boot_id, CLOCK_BOOTTIME on) deletes nothing; new boot_id: no age deletion before sync, cap
  count carried over (a reboot loop deletes at most 2 age days in all); missing state file =
  new boot; step while the process is down (same boot_id, the stored wall/BOOTTIME pair
  differs by more than 1 h): `hold`; crash after the unlink: the reserved count stays, no
  extra age day goes; crash before the unlink: count too high, nothing lost; hold across a
  new boot continues after sync; NTP synced but wrong forward (clock ahead of D0 by more
  than 2 days): cap stays in `stable`, D0 kept by age for 7 stable days, the event says
  "clock moved N days ahead of the newest data at T", budget deletes at full speed; back step
  deletes nothing more; free-space rule stops at `min_free_bytes` + margin and deletes only day
  files (and read bundles in 2d); retention off deletes nothing (also with low free space);
  budget below one day keeps protected days and reports over budget. One writer test with a
  temp dir.

Round 2a done (branch `t3/w39-0326-2a`, 2026-12-08). Measured day: 115.0 MiB plain, 9.84 MiB
gzipped (ROADMAP §9), so `RETENTION_MIN_BYTES` = 320 MiB and `GZ_RATIO_EST` = 11. Changed from
the plan: the sync state comes from `lw_sense::host::clock_synced` (the `ntp_adjtime` call needs
`unsafe`, which the workspace forbids); the open-incident sender is a store `Hooks` field that
`StoreHandle::set_open_incident` sets, so `session_run.rs` did not change.

Round 2b: analysis window, the heavy queue and the start of kept data. Size m. After 2a, after
0422 merges (0422 appends to `crates/lw-session/src/lib.rs`). **UI chain slot: right after
0419, before 0434** (design 0417 4.1 rule 3). **Not in parallel with 0434:** the queue is
process-wide (the web report cache `crates/lw-web/src/api/report_cache.rs` owns the
`LiveSession`, the run owns the store and the daily task), so it is made in `run_with` in
`crates/lw-run/src/lib.rs` and handed to the frontend and to `run_session`; that is more than
a `mod` line in the file that 0434 changes.
- Files: new `crates/lw-session/src/window.rs` (window of D5, `LoadOpts::from_day` field appended
  in `crates/lw-session/src/lib.rs`); `crates/lw-session/src/live.rs` (rebuild at day change:
  drop, then build; last report served as old); `crates/lw-session/src/restart_gap.rs` (the
  kept-data start as one more named gap for `cut_start_gaps`, ADR 0011, existing
  `MonitorGap`); `crates/lw-session/src/acc.rs` (the `monitor_gaps` line and `f_data_kept_from`,
  next to `f_lines_cut`) and `f_retention_age_waits` from the last `Retention` event; new
  `crates/lw-run/src/heavy_queue.rs` (one thread, nice 10 on Linux, D5 rule 8), made in
  `run_with` (`crates/lw-run/src/lib.rs`, see above); its handle goes to the store `Hooks` in
  `crates/lw-run/src/session_run.rs` (stable-mode age jobs) and to the report cache in
  `crates/lw-web/src/api/report_cache.rs` (window rebuild).
- Window size (owner Q1): `ANALYSIS_WINDOW_DAYS` (7), `ANALYSIS_WINDOW_SMALL_DAYS` (3) and
  `SMALL_RAM_MAX_BYTES` (384 MiB) in the lw-session `limits`; `MemTotal` read once by lw-run
  through lw-sense. Test: below the threshold the window is 3 days, unknown gives 7.
- Report field `kept_from`: `crates/lw-core/src/analyze/mod.rs` (one optional field, appended);
  `crates/lw-core/src/analyze/markdown.rs` (one line in the gaps part); the incident list first
  line (D4 rule 3); support pack `crates/lw-support-report/src/assess.rs` (EN and UK);
  ts-rs binding in `src/web/ui/src/api/` (generated); `src/web/ui/src/report.ts`,
  `src/web/ui/src/sessions.ts`, `src/web/ui/src/locale_en.ts`, `src/web/ui/src/locale_uk.ts`;
  committed `dist`. `f_retention_over_budget` the same way.
- Tests: an episode bad at the first kept tick gets `blinded` timing/monitor_gap and medium
  confidence; `kept_from` absent without a cut; the perf test
  (`crates/lw-session/src/analysis_tests/perf_tests.rs`, ignored) with a synthetic 60-day
  session in continuous mode **with every collector stream** stays within 96 MB VmHWM above
  base, ROADMAP §9 gets the number; a run-loop test with the fake prober asserts no host-late
  tick while the queue rebuilds a window; R4 item in `docs/LIMITS.md` and its report test
  (30-day line not shown in continuous mode, the kept-from line instead).

Round 2b hard cases (written before the code, 2026-12-08):

| Case | What the code does |
|---|---|
| Day change during a rebuild | The job builds the window it was given. The next request sees that the window day moved, takes the built report as the last one, drops the analyzer and puts one new job on the queue. |
| A rebuild that fails | The job sends the error. A request with a last report serves it, marked old; with no last report it gets the error. The next request puts a new job on the queue. |
| An outage that starts before the window | The loader pushes a `start` with `gap_s` (time from the session start to the first kept line) before the first kept line: ADR 0011 cuts the episode (`blinded` timing by `monitor_gap`, at most medium). It is counted once, in the window. |
| A resume across the window start | The run before the window is not read; the `start` of the first kept run keeps its stored `gap_s` (the made `start` does not go through `RunEnds`). |
| Two requests while a rebuild runs | Both get the last report marked old; the second puts no second job on the queue (one job per held session). |
| `MemTotal` unreadable | `None`: the window is 7 days (`ANALYSIS_WINDOW_DAYS`). |

Round 2b done (2026-12-09). Changes against the plan: the window logic is
`crates/lw-session/src/windowed.rs` (`WindowedSession`; the web report cache calls it), the queue
reaches the web through `lw_run::heavy_queue::install`; no `LoadOpts::from_day` field
(`LiveSession::open_from`); the heavy thread runs at normal priority (no safe `setpriority`
without a new dependency); the web `ReportResponse` has no `kept_from` field (the UI reads the
finding).

Round 2c: daily summaries. Size m. After 2b (uses the one-day window load and the heavy queue).
- [x] New `crates/lw-model/src/daily_summary.rs` (v1 type, D6), reader through its own `daily_readable` (coordinator 2026-12-09).
- [x] New `crates/lw-session/src/daily.rs`: build one day from the existing report; scheduler in
  lw-run (new file `crates/lw-run/src/daily_task.rs`, one spawn line in `spawn_tasks` of
  `crates/lw-run/src/session_run.rs`) that
  puts jobs on the heavy queue: after the day plus 10 min; catch-up starts 10 min after start,
  then one day per 5 min, newest first (ADR D6 rule 2).
- [x] Tests: a 3-day synthetic session gives 3 files with the expected availability and outages; an
  outage across midnight has `cut_at_end`; a day with a gap has `complete = false`; a v2 file is
  skipped and counted; a frozen v1 file (new `testdata/compat/daily-v1.json`) loads; catch-up of
  5 missing days builds none in the first 10 min and one per 5 min after (fake clock).
- From review 0450 r2 f1 (2b leftovers): the Sessions list shows the kept-data start
  (`crates/lw-web/src/api/sessions.rs`, its ts types, UI); one build permit for window builds,
  support packs and other session loads (r1 f8: today a pack load can run next to a queue job,
  ADR 0013 D5 rule 2), and the ADR states the case until then.
- [x] (cause in ROADMAP §9; the coordinator runs phase B) The 60-day peak grows 23 % from day 30 to day 60 at 82b4769f (ROADMAP §9; limit 1.25): find the cause
  (test process or analysis) and fix it or raise the margin with a reason.

Round 2d: bundle rules. Size s. After 0427 merges (needs its index and `read` mark).
- [x] `crates/lw-store/src/retention/bundles.rs` (new): read bundles by age (180), unread by the
  outer limit (365), share (10 %), budget order, free-space rule deletes read bundles only.
- [x] Tests: share; unread kept by share and free space, deleted by `max_bytes` last and by 365
  days with `max_bytes = 0`; non-network bundles go before network-caused ones
  (`retention/bundles_tests.rs`, `pass_tests.rs` `bundles_go_by_age_and_the_index_stays_as_it_is`; branch t3/w95-b8).

Round 3 open items (coordinator 2026-12-09):
- [x] Phase B of `sixty_day_continuous_session_window_memory` compares VmHWM, a high-water mark:
      Evidence (2026-12-13): not done; moved to task 0238 (W0, 2026-12-13), the task for bounded memory.
  after the first open sets the peak, a later open shows only the rise above it (ROADMAP §9,
  45851827: 2 048 kB for 1.63 M and 1.48 M window lines). Sample RSS per open, or open each
  window in a fresh process, so the ratio shows the window cost.

Docs per round: CHANGELOG `Unreleased`, CONTRACTS.md (daily summary format next to "Session
format", round 2c), `docs/CONFIG.md` or the example config for `[storage.retention]`.

Files beyond "Owned files" above that the rounds need (coordinator: add them to the briefs):
`crates/lw-model/src/{retention_cfg.rs,storage_cfg.rs,daily_summary.rs}` and the lw-model root
(append), `crates/lw-model/src/model.rs` (one `EventKind` variant last),
`crates/lw-run/src/{heavy_queue.rs,daily_task.rs,tick/open_incident.rs}`, one line in
`crates/lw-run/src/tick.rs`, lines in `crates/lw-run/src/session_run.rs` (`open`, `spawn_tasks`),
`crates/lw-run/src/lib.rs` (`run_with`, the queue; round 2b, not beside 0434),
`crates/lw-web/src/api/report_cache.rs` (round 2b), `crates/lw-check/src/retention.rs` and one
line in `crates/lw-check/src/lib.rs`, `crates/lw-core/src/analyze/{mod.rs,markdown.rs}` (one
field, one line; analyzer frozen, no new value), `crates/lw-support-report/src/assess.rs`,
`src/web/ui/src/{report.ts,sessions.ts,locale_en.ts,locale_uk.ts}`, `src/web/ui/src/api/`,
`src/web/ui/dist`, `docs/LIMITS.md`, `docs/ROADMAP.md`, `testdata/compat/**`.
