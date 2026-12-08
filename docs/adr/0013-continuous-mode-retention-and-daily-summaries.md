# 0013. Continuous mode keeps a data dir inside an age and a byte budget; daily summaries and bundles outlive day files

* Status: proposed
* Date: 2026-12-08

## Context

Owner decision O3 (docs/RELEASE-1.0.md, 2026-12-06): linkwatch runs all the time as a canary
(design 0417, docs/design/EVIDENCE-AND-CANARY.md). Task 0326 asks for deletion of old data by
age or by a storage budget. Design 0417 adds two items to the same decision: daily summaries
that outlive day files, for the statistics view (0429, section 3.0, step 7), and the budget and
retention of the incident evidence bundles (0427, section 2.2).

Facts that limit the design:

1. Layout today (`crates/lw-store/src/lib.rs`): `<data_dir>/<session>/<stream>-YYYYMMDD.jsonl`,
   one file per UTC day and stream; the day comes from the time of the line. Days before the
   current one become `.jsonl.gz` (`compress_old`, default on). `meta.json` and `summary.json`
   per session. `<data_dir>/.lock` lets one writer run per data dir. A running compression
   holds a claim (flock) on its `.jsonl` (`claim.rs`).
2. Size: 7 days of 2 paths at 1 s ticks is 35 MB on disk after gzip (ROADMAP §9), so about
   5 MB per closed day. The current day is plain JSON Lines and several times larger.
3. Disk modes today (`disk.rs`): below `min_free_bytes` (200 MiB) the writer drops samples and
   Wi-Fi lines; below `critical_free_bytes` (20 MiB) it writes nothing. Nothing is deleted.
4. A start continues the newest session when it stopped less than 12 h ago, or when it has no
   `summary.json` (crash), with the same measurement settings (`lw-run/src/session_choice.rs`).
   Otherwise it makes a new session. So one data dir holds many sessions in continuous use.
5. Memory (ROADMAP §9): the live analysis of 7 days holds 60 to 66 MB; the per-tick lists add
   about 6 MB per day, so about 30 to 35 days reach the 256 MB limit of the service
   (`MemoryMax=256M`). Task 0238 (bounded aggregates) is p2 and changes results slightly.
6. A precedent for a cut report exists: `LoadOpts::max_lines` reads the newest lines, and the
   report says so in `monitor_gaps` and `f_lines_cut` (`crates/lw-session/src/cap.rs`). ADR 0011
   marks an episode cut at its start by a named gap (`BlindCause::MonitorGap`).
7. The analyzer is frozen before 1.0 (design 0417, section 6): no new `Verdict`, cause name or
   `BlindCause` value.
8. Config keys are added only (C4). `[storage]` is `model::Storage`
   (`crates/lw-model/src/storage_cfg.rs`, `deny_unknown_fields`), read by the store, which
   imports no config crate.

## Decision

Retention is off by default: with no retention key set, linkwatch deletes nothing and every
report is the same as today. When it is on (continuous mode), the store keeps the **whole data
dir** inside an age limit and a byte budget, deletes **whole UTC days, oldest first**, and never
deletes the current day or data that an open incident or an unread bundle needs. Daily summaries
and evidence bundles are small files that outlive day files.

### D1. Config keys (additive, `[storage.retention]`)

A new struct `model::Retention` in a new file `crates/lw-model/src/retention_cfg.rs`, one new
field `retention: Retention` with `#[serde(default)]` at the end of `Storage`. No key moves.
`deny_unknown_fields` as the other tables.

| Key | Type, default | Meaning |
|---|---|---|
| `max_age_days` | `u32`, 0 | Day files of a UTC day older than this many calendar days are deleted. 0 = no age limit. |
| `max_bytes` | `u64`, 0 | Budget for all files of the data dir. 0 = no budget. |
| `bundle_share_pct` | `u8`, 10 | Most of `max_bytes` that bundles may take (design 0417 proposal). Used only with `max_bytes`. |
| `bundle_max_age_days` | `u32`, 180 | Read bundles older than this are deleted (design 0417 proposal). Used only when retention is on. |
| `daily_max_age_days` | `u32`, 0 | Daily summaries older than this are deleted. 0 = kept (about 2 KB per day). |

Rules:

1. **Retention is on** when `max_age_days > 0` or `max_bytes > 0`. Both may be set; a day goes
   when either rule says so. Reason: an age gives a person a promise ("the last 30 days"); a
   budget protects a small disk from a busy month. One rule alone fails one of the two.
2. Retention off: no deletion of any kind (also no bundle and no summary deletion), no analysis
   window (D5), today's disk modes. This is the "no retention" case of 0326 scenario 4.
3. Config check (`lw-config` validation and `linkwatch check`): `max_bytes` set and below
   `RETENTION_MIN_BYTES` (64 MiB, a `limits` constant: one plain current day of two paths plus
   margin) is refused with a `fix:` line; `bundle_share_pct` above 50 is refused (bundles must
   not push out the day files that the analysis reads).
4. A byte budget as a share of the free disk is not offered: free space changes with every write
   and with other programs, so the kept window would move by itself. `min_free_bytes` stays the
   guard for the disk (D3, rule 4).

### D2. Scope and unit: the whole data dir, whole UTC days

1. One pass covers every session dir under `data_dir` (fact 4: a canary makes a new session after
   each long stop; a budget per session does not bound the disk).
2. The unit is one **day of one session**: all stream files of that UTC day (`samples`, `events`,
   `wifi`, `speed`, `host`, and later streams) go together. A day is never half kept.
3. Order: oldest day first over all sessions; for the same day, the session that stopped first.
4. A session dir is never removed: `meta.json`, `summary.json`, `daily/` and `evidence/` stay,
   so the session stays in the list with "data deleted, summaries kept". When its daily summaries
   and bundles are also gone by their own age, the dir is removed (it then holds only
   `meta.json` and `summary.json`).
5. **Size counts as on disk**: the file length (`metadata.len()`) of each file, so a `.jsonl.gz`
   counts at its compressed size and the current plain `.jsonl` at its plain size. Reason: the
   budget protects the disk, and the disk holds those bytes. Block rounding is ignored (small next
   to 5 MB days).
6. The pass reads directory entries and file lengths only, never file content.

### D3. When the pass runs and what it never deletes

1. The store writer runs the pass on its own blocking task, as the compression: at open, once per
   hour (`RETENTION_EVERY`, 1 h), and at once when the disk check finds free space below
   `min_free_bytes`. Only the holder of `<data_dir>/.lock` runs it, so two processes never delete
   at the same time. Never in the tick loop.
2. **Protected** (never deleted by any rule, also over the budget):
   - the current day by the clock, the day before it, and every day after it (a file dated in the
     future after a clock step);
   - the newest day of the live session (the file the writer has open);
   - a day file whose compression claim is held (it is skipped in this pass);
   - every day from 120 s before the onset of an **open incident** of the live session to now,
     at most `PROTECT_OPEN_MAX_DAYS` (3) days, until its bundle is written (design 0417 2.1:
     the bundle copies that window). For a longer incident the bundle names the middle part
     that is gone as "not kept" (its "not seen" list).
3. Pass order when retention is on:
   1. Age: every unprotected day older than `max_age_days`.
   2. Own age of small files: read bundles older than `bundle_max_age_days`; daily summaries older than
      `daily_max_age_days` when it is set.
   3. Bundle share: while bundles take more than `bundle_share_pct` of `max_bytes`, the oldest
      read bundle goes; bundles of incidents that are not network-caused go before
      network-caused ones (design 0417 2.2).
   4. Budget, while the data dir is above `max_bytes` or free space is below `min_free_bytes`:
      the oldest unprotected day; when no such day is left, the oldest read bundle; then the
      oldest unread bundle; then the oldest daily summary.
4. Disk modes (fact 3) stay as they are and act after the pass: when the pass cannot free enough
   (only protected data is left), the writer goes to `events_only` and `stopped` as today.
5. **Unread bundle**: a bundle that no person opened (UI panel, CLI `linkwatch evidence`, or a
   support pack that included it). The bundle index (0427) keeps a `read` mark. An unread bundle
   is never deleted by age (step 2) or by its share (step 3), only by the budget after all
   unprotected day files and all read bundles are gone (step 4).
6. Every deletion is logged (`tracing::info`, day, session, bytes) and written as one event
   `RetentionDeleted` per pass in the live session (day list, bytes, rule: `age`, `budget`,
   `free_space`, `bundle_age`, `bundle_share`). A new `EventKind` variant at the end: older
   readers read it as `EventKind::Unknown` (`#[serde(other)]`).

### D4. Incidents that start before the kept data

The start of the kept data of a session is the first line of its oldest kept day, or the start
of the analysis window (D5), whichever is later. The analysis treats that point as a named
gap of ADR 0011 (an existing `BlindCause::MonitorGap`, no new value, fact 7):

1. An episode that is bad at the first kept tick of its path is cut at its start: its finding
   gets the `blinded` entry (element `timing`, by `monitor_gap`) and at most `medium`
   confidence. Its start is shown as "before <time>", and its duration is a lower bound.
2. It is counted once, inside the kept data. No incident is joined with deleted data.
3. The report names the start of the kept data: one `monitor_gaps` line and one finding
   `f_data_kept_from` (new `Msg` code, EN and UK) with the time and the rule (`age`, `budget`,
   `window`), and a new optional report field `kept_from` (`Option<DateTime<Utc>>`, ts-rs
   binding). The finding and field are absent when nothing was cut. Every surface shows it:
   Markdown, support pack (EN and UK), web report and the Sessions list. The headline is not
   changed (it is about the network).

### D5. Memory bound of the analysis (without 0238)

1. When retention is on, the live analysis (`LiveSession`, the web report) and the daily summary
   builder read at most the last `ANALYSIS_WINDOW_DAYS` (7) calendar days of the session, or
   `max_age_days` when it is smaller. Reason: 7 days hold 60 to 66 MB (fact 5), far below
   256 MB with room for the web and a summary build, on any session length.
2. The window moves once per UTC day (and when a pass deleted a day inside it). Then the live
   session drops its analyzer first and rebuilds from the window on a blocking task. While it
   builds, the web serves the last finished report, marked as old. No two analyzers exist at the
   same time (no double peak).
3. Longer history comes from daily summaries (D6), not from the analyzer.
4. The CLI `analyze` reads all kept days of a session, as today (a person's own command, not
   under the service limit). Its report has the `kept_from` line when days were deleted.
5. Retention off: no window; today's unbounded analysis, and the R4 note above 30 days stays.
6. 0238 is not needed for the bound. If it lands later, it can widen the window; that needs no
   new ADR.
7. Stated bound, proven in step 2 by the perf test with a synthetic 60-day session in continuous
   mode: VmHWM of the analysis stays within 96 MB above the base (7-day window plus one rebuild),
   and does not grow with the session length.

### D6. Daily summaries

1. File: `<data_dir>/<session>/daily/YYYYMMDD.json`, one per UTC day of data, written with
   `write_atomic`. They are written in every mode (retention off too): they are new files that no
   report reads, so golden files do not change. They are deleted only when retention is on (D3).
2. When: after the UTC day ends, plus `DAILY_SUMMARY_DELAY` (10 min, so the last lines are on
   disk), on a blocking task with the window load of one day plus 1 h before it (for episode
   context). Also at open, for each day that has day files and no summary or an older `v`.
   Rebuild from day files is possible for as long as the day files exist.
3. Content is made by the existing analyzer for that day (no new rule): a summary formats the
   report. Fields (v 1):

   | Field | Type | Meaning |
   |---|---|---|
   | `v` | `u32` | Format version, `DAILY_SCHEMA_VERSION` 1. |
   | `day` | date | The UTC day. |
   | `session` | string | Session name. |
   | `generator` | string | linkwatch version that wrote it. |
   | `complete` | bool | False when the day has a monitor gap of the session, or is the first or last day of data. |
   | `paths[]` | `iface`, `measured_s`, `bad_s`, `outages`, `longest_s` | Per path; availability = 1 - `bad_s`/`measured_s`. Unmeasured time is never counted as good. |
   | `outages[]` | `start`, `end`, `verdict`, `attribution`, `confidence`, `paths`, `cut_at_start`, `cut_at_end` | Incidents that start on this day; one that runs past midnight has `cut_at_end`. At most `DAILY_OUTAGES_MAX` (50), then `outages_more`. |
   | `blame` | `network_s`, `observer_s`, `inconclusive_s` | Bad seconds by attribution. |
   | `worst_hours[]` | `hour`, `bad_s` | The 3 hours with the most bad seconds. |
   | `trust` | `observer_trust`, `host_alerts` | Canary health facts of the day (0435 reads them). |
   | `monitor_gaps_s` | `u64` | Seconds of the day with no data. |

4. Format rule: the same as the session format (CONTRACTS.md): new fields are optional; a reader
   ignores unknown fields; a rename, removal or new meaning needs a step of `v`; a reader skips a
   summary with a higher `v` and counts it. The type lives in lw-model; the reader uses
   `stored_line::readable`. A compat test pins a v1 file (as `frozen-v0.13.0` does for lines).
5. A day with no data has no file. The statistics view (0429) shows it as "not measured", never as
   fine.

### D7. Evidence bundle budget and retention (fixes design 0417 2.2)

| Item | Decision |
|---|---|
| One bundle | 64 KB compressed target; over it, the middle part becomes 1 min aggregates first (0427). |
| Per day | 5 MB; after that, only bundles of network-caused incidents and of person marks are written; the others get an index entry "not written: daily bundle limit". |
| All bundles | at most `bundle_share_pct` (10 %) of `max_bytes`, by D3 step 3. With no `max_bytes`: no share limit. |
| Retention | read bundles: `bundle_max_age_days` (180); unread bundles: no age limit (D3 rule 5). |
| Counted | in `max_bytes`, at file length. |
| Retention off | bundles are written and never deleted (as day files). |

## Hard cases

| Case | What happens | Why |
|---|---|---|
| Disk fills during a bad night | Free space below `min_free_bytes` starts a pass at once. Old unprotected **day files go first**, then read bundles, then unread bundles. Today and yesterday, open-incident days and the bundles of the night stay. If only protected data is left, the writer goes to `events_only`, then `stopped`, as today. Retention off: today's disk modes only. | Day files are the bulk (5 MB per day) and are older than the night's bundles; bundles are the long memory of a canary (design 0417 2.2). The per-day bundle limit (5 MB) bounds what the night adds. |
| Clock steps back one day | Lines go to the file of the earlier day (today's rule). The age reference is the clock's today, so the pass deletes less, not more. The newest day of the live session is protected, also when it is now "in the future". | A step back never makes data older. |
| Clock steps forward one day | The store compares the wall clock with the monotonic clock (`clock::mono_ns`) between passes. When the wall clock moved more than 1 h further than the monotonic one, age deletion waits `RETENTION_JUMP_HOLD` (24 h of monotonic time); budget and free-space deletion go on. Days after the clock's today are protected. | A wrong forward step must not delete a day early; a real budget problem must still be solved. |
| A session with a gap of 3 days | Age counts calendar days, so a 30-day limit keeps 27 days of data. Days with no data have no day file and no summary. The episode at the end of the gap is cut at its start (ADR 0011). | "The last 30 days" is what a person reads; unmeasured days are never shown as fine. |
| Budget smaller than one day | Refused at config check below 64 MiB. At run time (more paths, a larger profile) protected days stay over the budget; the report and `check` show `f_retention_over_budget` (new `Msg`, EN and UK) with the size of the protected data. | Today's data is never deleted (0326 scenario 2). The person sees why the budget is not met. |
| Data dir holds two sessions | One pass over all sessions, oldest day first (D2). Only the lock holder deletes; the live session's protected days stay. A reader (CLI, web) that finds a listed file gone treats that day as not kept, not as an error. | One writer per data dir (`.lock`). A per-session budget would not bound the disk. |
| Pi, 256 MB RAM (ROADMAP §9) | Analysis window 7 days (about 65 MB), rebuilt after the old analyzer is dropped; a summary build loads one day (about 10 MB); the pass holds only a file list. Stated bound in D5 rule 7. | Bounded by the window, not by the session length. |

## Consequences

* Good: no retention key = today's behaviour; golden files do not change.
* Good: one budget for the whole data dir: a canary on a Pi cannot fill its card.
* Good: months of statistics from small daily summaries (about 2 KB per day).
* Good: the memory bound holds without 0238, so results do not change.
* Good: an incident cut by retention uses the existing ADR 0011 mark; no new analyzer value.
* Bad / cost: in continuous mode the web report covers at most 7 days; longer only in summaries.
* Bad / cost: two new `Msg` codes, one new event kind, one report field, one new file kind.
* Bad / cost: a forward clock step delays age deletion by 24 h.
* Bad / cost: the window rebuild costs a 7-day load once per day (about 6 s on the Docker VM of
  ROADMAP §9, 3 to 6 times more on a Pi), on a blocking task.
* Bad / cost: unread bundles can stay over their share until the budget forces them out.

## Alternatives considered

* Age only: does not protect a small disk. Budget only: no promise a person can read.
* A budget per session: a canary makes a new session after each long stop; the disk is not
  bounded.
* A budget as a share of free disk: the window moves with other programs' writes.
* Count uncompressed bytes: the disk holds the compressed ones; a budget would delete too much.
* Delete line by line inside a day: rewrites gzip files; breaks the read positions of
  `LiveSession`; day files are the natural unit.
* Summaries at data-dir level (`<data_dir>/daily/`): a session dir stays while it has
  summaries anyway (D2 rule 4), and one dir per session keeps ownership simple.
* Bound the memory with 0238 first: changes results; the owner ranked it low (O3).
* Bundles before day files when the disk fills: deletes the incident memory to keep raw data
  that is older.

## Open questions for the owner

* Q1. The analysis window in continuous mode: fixed 7 days, or equal to `max_age_days` (only safe
  up to about 25 days on a Pi)? Recommended: 7 days, a constant; months come from summaries.
* Q2. The packaged config (`packaging/linkwatch.toml`, new installs only; `dpkg` keeps an edited
  config): ship retention on with `max_age_days = 30` and `max_bytes = 1 GiB`? Recommended: yes,
  because the canary is the default use; the code default stays off for every old config.
* Q3. Unread bundles have no age limit (only the budget removes them). Recommended: yes; an
  incident nobody looked at yet is the evidence a person may need later.
