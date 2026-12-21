# 0013. Continuous mode keeps a data dir inside an age and a byte budget; daily summaries and bundles outlive day files

* Status: accepted
* Date: 2026-12-08 (owner answers Q1-Q3 the same day)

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
   window (D5), today's disk modes, the same reports. This is the "no retention" case of 0326
   scenario 4. **One change applies also with retention off:** daily summaries are built and
   written (D6), so the statistics view (0429) works in every mode. They are new files in
   `daily/` that no report reads (golden files do not change), and their build is rate-limited
   on the serial low-priority queue (D5 rule 8, D6 rule 2), so it does not load the host.
3. Config check (`lw-config` validation and `linkwatch check`): `max_bytes` set and below
   `RETENTION_MIN_BYTES` is refused with a `fix:` line; `bundle_share_pct` above 50 is refused
   (bundles must not push out the day files that the analysis reads).
   - The floor must hold the worst protected set (D3 rule 2): one plain current day, yesterday
     gzipped, up to 3 gzipped days of an open incident, twice for margin. Not measured yet (the
     Mac cannot compile; round 2a measures it first). **Estimate:** core streams 5 MB per day
     gzipped (ROADMAP §9: 35 MB for 7 days), at a gzip ratio of 8 to 12 that is 40 to 60 MB
     plain; collector streams add up to 8.7 MB plain per day (0422 5.6, 0421 up to 2.6, 0425 up
     to 0.5 MB). Protected set: up to 70 MB plain + 4 x about 6 MB gzipped, about 95 MB. Floor
     estimate: **192 MiB** (2 x 95 MB = 190 MB, about 181 MiB, rounded up to the next 64 MiB step; the one rounding rule, also for the measured value below).
   - **Method (round 2a, before the constant is fixed):** `store::synth` writes 2 days of 2 paths
     at 1 s ticks with every stream, the collector streams included; measure the plain size of
     one day and its gzipped size. `RETENTION_MIN_BYTES` = 2 x (plain day + 4 gzipped days),
     rounded up to the next 64 MiB step; the measured numbers go into the doc comment of the constant and into
     ROADMAP §9. `GZ_RATIO_EST` (D2 rule 5) = plain / gzipped from the same run, rounded down.
   - **Measured (round 2a, 2026-12-08; review 0448 f8):** one day of all streams is 115.0 MiB
     plain and 9.84 MiB gzipped (ratio 11.7; a recorded 20 min session gives 10.8). The floor is
     2 x (115.0 + 4 x 9.84) = 309 MiB, rounded up to the next 64 MiB step: **`RETENTION_MIN_BYTES`
     = 320 MiB** (it replaces the estimate of 192 MiB: the estimate had the core streams of
     ROADMAP §9 only, 5 MB gzipped per day, not the host and Wi-Fi streams). `GZ_RATIO_EST` = 11.
     The floor counts the plain current day at its full length, while the budget counts it at
     length / `GZ_RATIO_EST`; by the budget's measure the protected set is about 100 MiB. So the
     floor refuses some budgets that would work. Kept as the method above says (320 MiB is about
     4 % of an 8 GB card); whether the floor should use the budget's measure is an owner
     decision.
4. A byte budget as a share of the free disk is not offered: free space changes with every write
   and with other programs, so the kept window would move by itself. `min_free_bytes` stays the
   guard for the disk (D3 step 4.5).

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
   counts at its compressed size. Reason: the budget protects the disk, and the disk holds those
   bytes. Block rounding is ignored (small next to 5 MB days). Exception: a plain `.jsonl` (the
   current day, or a day whose compression waits) counts for the **budget** at its length divided
   by `GZ_RATIO_EST` (a `limits` constant, measured in round 2a, D1 rule 3), because the gzip
   after midnight makes it that small; otherwise a pass at 23:00 deletes an old day that the
   gzip at 00:05 makes unnecessary. The free-space rule (D3 step 4.5) reads the real free space,
   so it sees the real plain size.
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
     that is gone as "not kept" (its "not seen" list). **Channel:** lw-run sends the onset to
     the store through a `tokio::sync::watch<Option<DateTime<Utc>>>` that the tick loop sets
     from `VerdictTrack::outage_since` (`crates/lw-run/src/tick/verdict_track.rs`) while the
     live verdict is an outage, and clears when it ends and the bundle delay (0427: close plus
     60 s) has passed. The store reads the newest value at each pass; it gets no other live
     state (lw-store imports no lw-run or lw-live).
3. **Age guards** (the age rule trusts no single clock reading, and no process memory):
   1. **Reference day** = the earlier of the clock's today and (the newest day file of any
      session + 1). `open` takes this file list in `prepare`, before the first record (the
      `Start` event of `session_run.rs` writes a day file right after `open`), and the pass uses
      that list until the writer has written for one full hour. A clock wrong forward at open
      then deletes nothing more: the newest day file was written before.
   2. **Clock state.** The store keeps one of four states, read from the "in sync" signal
      (behind a `Hooks` function so tests set it) and from the state file of rule 3.
      **Signal used (round 2a, review 0448 f2):** the kernel flag (`ntp_adjtime`, `modes = 0`)
      needs `unsafe`, which the workspace forbids, and no crate in the lock file has a safe
      wrapper. So `crates/lw-sense/src/host/clock.rs` (`clock_synced`) counts only a time daemon that proves a
      sync: systemd-timesyncd (`/run/systemd/timesync/synchronized`, made only after a sync on
      this boot) or chrony with a tracking answer that says synced. An ntpd or openntpd pid
      file, a chrony that does not answer, or no daemon is `unsynced`. **Gap and its guard:** a
      host with only ntpd never deletes by age (budget and free space still bound the disk; the
      `check` line says "clock not in sync"); a daemon that loses its sync later and steps the
      clock is caught by the step check against CLOCK_BOOTTIME below (`hold`). In the table,
      "`STA_UNSYNC` set" reads as "no proof of sync".

      | State | When | Age deletion |
      |---|---|---|
      | `unsynced` | `TIME_ERROR`, `STA_UNSYNC` set, or the call fails (not Linux) | none |
      | `hold` | a step while synced before and after: between two passes the wall clock moved more than 1 h further than CLOCK_BOOTTIME | none for `RETENTION_JUMP_HOLD` (24 h of CLOCK_BOOTTIME) |
      | `suspect` | synced, but less than `STABLE_SYNC` (24 h of CLOCK_BOOTTIME) since a new boot, the end of a hold, or the change from `unsynced` | at most `AGE_DAYS_PER_DAY` (2) days per 24 h |
      | `stable` | synced for 24 h with no step | no day cap (unless `ahead`, guard 6) |

      **A step while the process is down (same boot):** each pass and `close` write the pair
      (wall time, CLOCK_BOOTTIME) into the state file of rule 3. The first pass after `open`
      compares the clock with that pair when `boot_id` is the same: when the wall clock moved
      more than 1 h further than CLOCK_BOOTTIME since the pair, the state is `hold`, as for a
      step during the run (a correction if the stored state was `unsynced`, see below).

      A step that comes with the change `unsynced` -> synced (the first NTP sync after boot, a
      Pi without RTC that starts in 1970 or at its last saved time) is a **correction, not a
      jump**: no `hold`; the state goes to `suspect`. Budget and free-space deletion go on in
      every state.
   3. **State file** `<data_dir>/.retention-state.json` (`write_atomic`, `v` 1, written at each
      pass, at `close`, and before each age deletion): `boot_id`, the pair (wall time,
      CLOCK_BOOTTIME) at write, the state and since when (CLOCK_BOOTTIME and wall time),
      `hold_left_s`, the cap window start, the count of age days deleted in it, and
      `pre_step_newest_day` (guard 6). **Crash order: reserve, then unlink.** Before an age
      deletion the store writes the state file with the count already raised by the days it
      is about to delete (and their list); only then it unlinks them. A crash after the unlink
      keeps the count; a crash before it leaves the count too high, which only slows deletion
      (the safe side). The next pass clears listed days that are already gone. CLOCK_BOOTTIME (`lw_sense::clock::boot_ns`, which the store
      already imports) counts across a restart of the process and across suspend, so with the
      same `boot_id` a restart continues the hold, the stable time and the cap; **a restart
      during a hold deletes nothing**. With a new `boot_id` the state starts as `unsynced`,
      then `suspect` after sync (a new boot is never `stable` at once); `hold_left_s` and the
      cap count carry over, and the cap window restarts only after 24 h on one boot. **A hold
      continues across a new boot:** `hold_left_s` keeps counting down on the CLOCK_BOOTTIME of
      the new boot, from the time the clock is synced; the state is `unsynced` first, then
      `hold` until `hold_left_s` is 0, then `suspect`. So a crash
      loop or a reboot loop (power cuts under 24 h) deletes at most 2 age days in all until the
      host runs 24 h synced. A missing or unreadable state file counts as a new boot.
   4. **Stable mode** has no day cap. The age backlog then runs as a job of the serial
      low-priority queue (D5 rule 8): the store gets a queue handle through `Hooks` (a
      `Fn(Job)`), at most `AGE_BATCH_DAYS` (10) days per job, one job per pass. Without a
      handle (tests, CLI) the store runs the job on its own blocking task. A 200-day dir with
      `max_age_days = 30` is clean in about 17 passes (17 h) after the clock is stable.
   5. **The waiting is visible.** Each pass that changes the state, or deletes, writes one event
      `Retention` (D3 rule 7) with the state, since or until, and `age_backlog_days` (unprotected
      days older than the age limit). Surfaces: the `check` line of round 2a
      (`crates/lw-check/src/retention.rs`), the web status, and a report finding
      `f_retention_age_waits` (new `Msg`, EN and UK) that the session loader makes from the last
      such event while age deletion does not run or the backlog is not 0. Texts: "age deletion
      waits: clock not in sync since <T> (<N> old days kept)"; "age deletion waits after a clock
      step until <T> (<N> old days kept)"; "age deletion runs slowly while the clock is new
      (<N> old days left)"; "clock moved <N> days ahead of the newest data at <T> (age deletion
      runs slowly)" (guard 6). A Pi with no RTC and no NTP then shows the reason, not a silent full
      card; the budget and free-space rules still bound the disk.
   6. **Clock ahead of the data (`ahead`).** NTP can be synced and still wrong forward, and a
      synced clock after a long stop is far ahead of the newest data too. The store keeps
      `pre_step_newest_day` (D0): the newest day file of the `prepare` list at open, or the
      newest day file before a step, saved in the state file. While the clock's today is more
      than `AGE_DAYS_PER_DAY` (2) days after D0, the state has the flag `ahead` with N = today -
      D0: the 2-day cap of `suspect` stays also in `stable`, and D0 itself is not deleted by age
      until the clock has been `stable` for `AHEAD_PROTECT` (7 days of CLOCK_BOOTTIME, summed
      over boots in the state file) after the step. Status and finding: "clock moved N days
      ahead of the newest data at T" (`f_retention_age_waits`, EN and UK). The flag ends when
      no unprotected day older than D0 is left in the age backlog and the 7 days have passed.
      Cost: a Pi that was off for 40 days deletes its old days slowly (2 per day) after it
      starts again; the byte budget and the free-space rule still bound the disk at full speed.
4. Pass order when retention is on:
   1. Age: unprotected days older than `max_age_days` from the reference day of guard 1, by the
      clock state of guard 2 (cap in `suspect` and while `ahead`, queue jobs in `stable`).
   2. Own age of small files: read bundles older than `bundle_max_age_days`; unread bundles
      older than `UNREAD_BUNDLE_MAX_DAYS` (365, also when `max_bytes` is 0, so free space is
      not their only limit); daily summaries older than `daily_max_age_days` when it is set.
   3. Bundle share: while bundles take more than `bundle_share_pct` of `max_bytes`, the oldest
      read bundle goes; bundles of incidents that are not network-caused go before
      network-caused ones (design 0417 2.2).
   4. Budget, only while the data dir is above `max_bytes`: the oldest unprotected day; when no
      such day is left, the oldest read bundle; then the oldest unread bundle; then the oldest
      daily summary. Only this rule may delete unread bundles under their age limit and
      summaries under theirs.
   5. Free space, only while free space is below `min_free_bytes` (another program can fill the
      disk): the oldest unprotected day, then the oldest read bundle, and nothing else. It stops
      when free space reaches `min_free_bytes` + `FREE_MARGIN_BYTES` (100 MiB, so the next
      check does not start it again at once). Unread bundles and summaries are small (they
      cannot free 200 MiB) and are the long memory; this rule never deletes them.
5. Disk modes (fact 3) stay as they are and act after the pass: when the pass cannot free enough
   (only protected data, unread bundles and summaries are left), the writer goes to
   `events_only` and `stopped` as today.
6. **Unread bundle**: a bundle that no person opened (UI panel, CLI `linkwatch evidence`, or a
   support pack that included it). The bundle index (0427) keeps a `read` mark. An unread bundle
   is deleted only by its outer age limit (365 days, step 2) or by `max_bytes` after all
   unprotected day files and all read bundles are gone (step 4); never by its share or by free
   space. The bundle rules (step 2 for bundles, step 3, the bundle part of steps 4 and 5) need
   the 0427 index; they come in a round after 0427 merges. Until then the pass sees no bundles.
7. Every deletion is logged (`tracing::info`, day, session, bytes) and written as one event
   `Retention` per pass in the live session (day list, bytes, rule: `age`, `budget`,
   `free_space`, `bundle_age`, `bundle_share`; and the clock state of guard 5). A new `EventKind` variant at the end: older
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
   the incident list (its first line: "incidents from <time>; older data deleted", 0326
   scenario 1), Markdown, support pack (EN and UK), web report and the Sessions list. The
   headline is not changed (it is about the network).

### D5. Memory bound of the analysis (without 0238)

1. When retention is on, the live analysis (`LiveSession`, the web report) and the daily summary
   builder read at most the last `ANALYSIS_WINDOW_DAYS` (7) calendar days of the session, or
   `max_age_days` when it is smaller. Reason: 7 days hold 60 to 66 MB (fact 5, before the
   collector streams), far below the 256 MB limit, with room for the web and the queue of
   rule 8, on any session length. **Which 256 MB:** the cgroup limit `MemoryMax=256M` of the
   service unit (`deploy/linkwatch.service`); the whole service must stay under it. A Pi with
   256 MB total RAM has less for the service (kernel, other programs): there the window is 3
   days (owner decision Q1, the small-host rule below).
   **Small host (owner 2026-12-08, Q1):** when `MemTotal` (`/proc/meminfo`, read once at start
   by lw-run through lw-sense and passed in) is below `SMALL_RAM_MAX_BYTES` (384 MiB), the
   window is `ANALYSIS_WINDOW_SMALL_DAYS` (3). Reason in `limits`: a board with 256 MB RAM
   reports about 230 MB `MemTotal`, the next common size (512 MB) about 430 to 470 MB; 384 MiB
   lies between, and on a 256 MB board the kernel and other programs share the RAM with the
   service, so 7 days (about 65 MB plus the heavy job) leave too little. Unknown `MemTotal`
   (not Linux, read error): 7 days.
2. The window moves once per UTC day (and when a pass deleted a day inside it). Then the live
   session drops its analyzer first and rebuilds from the window on the queue of rule 8. While it
   builds, the web serves the last finished report, marked as old. No two analyzers exist at the
   same time (no double peak).
3. Longer history comes from daily summaries (D6), not from the analyzer.
4. The CLI `analyze` reads all kept days of a session, as today (a person's own command, not
   under the service limit). Its report has the `kept_from` line when days were deleted.
5. Retention off: no window; today's unbounded analysis, and the R4 note above 30 days stays.
6. 0238 is not needed for the bound. If it lands later, it can widen the window; that needs no
   new ADR.
7. Stated bound, proven in step 2 by the perf test with a synthetic 60-day session in continuous
   mode, **with every collector stream** (0421, 0422, 0425 lines in `store::synth`): VmHWM of
   the analysis stays within 96 MB above the base (7-day window, plus the one heavy job of
   rule 8), and does not grow with the session length. If the collector streams push it over,
   the window constant goes down (not the bound up) and the ADR gets the measured number.
8. **One serial low-priority queue** for heavy work: the window rebuild, the daily summary build
   and the summary catch-up (D6 rule 2) run on one dedicated thread, one job at a time, in this
   order of priority. On Linux the thread sets its own nice value to `HEAVY_NICE` (10) with
   `setpriority` on its thread id; elsewhere it runs at normal priority. So two analyzers never
   exist at the same time (one memory peak), and the tick loop keeps its CPU. The retention pass
   is not on this queue (it reads only file lengths).
9. Perf check of the tick loop: a test runs the 60-day window rebuild and a summary build while
   the run loop ticks with the fake prober, and asserts no host-late tick
   (`classify::Late::host_late`, the existing late rule).

### D6. Daily summaries

1. File: `<data_dir>/<session>/daily/YYYYMMDD.json`, one per UTC day of data, written with
   `write_atomic`. They are written in every mode (retention off too, stated under D1 rule 2):
   they are new files that no report reads, so golden files do not change. They are deleted only
   when retention is on (D3).
2. When: after the UTC day ends, plus `DAILY_SUMMARY_DELAY` (10 min, so the last lines are on
   disk), as one job on the queue of D5 rule 8, with the load of that UTC day alone. **Changed
   (coordinator 2026-12-09, owner question D10 (pending)):** the first text had "one day plus 1 h
   before it (for episode context)". The report totals (ticks, availability, hour rows) cover
   every line that is read, so that hour would go into the availability of the day, and a clip
   rule would be a second availability rule. The day is read alone; older days of the session
   are cut by the kept-data cut (D4, ADR 0011), so an outage across midnight is `cut_at_end` on
   its first day and `cut_at_start` on the next, and a reader joins the two. **Catch-up** (days that have day files and no summary, or an older
   `v`; for example about 30 days after the upgrade that brings this feature): it does not run
   at open. It starts `CATCHUP_START_DELAY` (10 min) after the start, then builds one day per
   `CATCHUP_EVERY` (5 min), newest day first, on the same queue, so 30 days take about
   2.5 h and the host sees one short job at a time (no observer incidents from linkwatch
   itself). Rebuild from day files is possible for as long as the day files exist.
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
   The version check is `daily_summary::daily_readable` against `DAILY_SCHEMA_VERSION`, not
   `stored_line::readable` (the line version steps apart from it; coordinator 2026-12-09).
6. How the fields come from the report (round 2c): `paths[]` from the report rows of the path
   (`measured_s` = ticks x tick, `bad_s` from `availability_pct`, so observer ticks are in
   neither); `outages[]` from `analyze::incident_spans` (the one overlap rule; `verdict`,
   `attribution` and `confidence` of the episode that names the incident: its longest
   network-caused episode, else its longest episode; `kind` is `network`, `observer`,
   `inconclusive` or `load` as the report totals count the incident, and only `network` is a
   network outage: the `verdict` of another kind names a layer, not a network cause); `blame` by `Episode::is_network_caused`,
   `is_inconclusive` and the observer attribution (a load-provoked episode is in none);
   `worst_hours` by UTC hour from the non-observer episodes; `trust.observer_trust` is the
   report's trust level, `host_alerts` the `host_alert` events of the day; `monitor_gaps_s` from
   the loader's session gaps plus the time before the first and after the last line of the day
   (`DAILY_EDGE_SLACK_S`). `attribution`, `confidence` and `observer_trust` are stored as their
   snake_case names, because lw-model cannot import the lw-core types.
7. Build states (round 2c):

   | State | What happens |
   |---|---|
   | Day files deleted by retention before the build | The day has no files: it is not in the catch-up list, and no summary is made (rebuild needs day files, rule 2). |
   | Restart during a build | `write_atomic`: the old file or the new file, never half a file. A missing file is built again by catch-up. |
   | Clock steps back across midnight | No day is built before its end + `DAILY_SUMMARY_DELAY` by the clock, so the day that the clock is in again is not built. Accepted limit (review 0454 f8): when that day already has a summary, the lines written after the step are not in it; the summary is not built again (it exists, with the current `v`). |
   | A day with no samples | No file (rule 5); the job ends "empty", and the day is not tried again in this session. |
   | A session that starts at 23:59 UTC | The first day has one minute of data: `complete` = false (first day), `monitor_gaps_s` about 86 340. |
   | The build fails | Tried again at the next catch-up slot, at most `DAILY_BUILD_TRIES` (3) times in one session; a restart tries again. A failure never blocks the other days. |

8. A day with no data has no file. The statistics view (0429) shows it as "not measured", never as
   fine.

### D7. Evidence bundle budget and retention (fixes design 0417 2.2)

| Item | Decision |
|---|---|
| One bundle | 64 KB compressed target; over it, the middle part becomes 1 min aggregates first (0427). |
| Per day | 5 MB; after that, only bundles of network-caused incidents and of person marks are written; the others get an index entry "not written: daily bundle limit". |
| All bundles | at most `bundle_share_pct` (10 %) of `max_bytes`, by D3 step 4.3. With no `max_bytes`: no share limit. |
| Retention | read bundles: `bundle_max_age_days` (180); unread bundles: `UNREAD_BUNDLE_MAX_DAYS` (365) as an outer limit (D3 rule 6). |
| When | the bundle rules come in a round after 0427 merges (D3 rule 6). |
| Counted | in `max_bytes`, at file length. |
| Retention off | bundles are written and never deleted (as day files). |

## Hard cases

| Case | What happens | Why |
|---|---|---|
| Disk fills during a bad night | Free space below `min_free_bytes` starts a pass at once. Old unprotected **day files go first**, then read bundles; the free-space rule stops at `min_free_bytes` + 100 MiB and never deletes unread bundles or summaries (D3 step 4.5). Only `max_bytes` (step 4.4) may go on to unread bundles. Today and yesterday, open-incident days and the bundles of the night stay. If only protected data, unread bundles and summaries are left, the writer goes to `events_only`, then `stopped`, as today. Retention off: today's disk modes only. | Day files are the bulk (5 MB per day) and are older than the night's bundles; bundles are the long memory of a canary (design 0417 2.2). The per-day bundle limit (5 MB) bounds what the night adds. |
| Clock steps back one day | Lines go to the file of the earlier day (today's rule). The age reference is the earlier of the clock's today and newest day file + 1, so the pass deletes less, not more. The newest day of the live session is protected, also when it is now "in the future". | A step back never makes data older. |
| Clock wrong forward at open (bad RTC, no NTP yet) | The reference day is newest day file + 1 (D3 guard 1), so nothing more is old; while the kernel reports the clock unsynced, age deletion does not run (guard 2). | A first pass must not delete every unprotected day. |
| Clock steps forward one day during the run | The store compares the wall clock with CLOCK_BOOTTIME between passes. When the wall clock moved more than 1 h further while synced before and after, the state is `hold` for 24 h (kept in the state file, so a restart does not end it), then `suspect` with at most 2 days per 24 h, then `stable` after 24 h of sync. A wrong clock that stays (and writes future-dated files that move guard 1) costs at most 2 days in the first 48 h, never all days at once. A step at the first sync after boot is a correction: no hold, `suspect`. The `check` line and `f_retention_age_waits` show the hold and its end. Budget and free-space deletion go on. Days after the clock's today are protected. | A wrong forward step must not delete days early; a real budget problem must still be solved. |
| A session with a gap of 3 days | Age counts calendar days, so a 30-day limit keeps 27 days of data. Days with no data have no day file and no summary. The episode at the end of the gap is cut at its start (ADR 0011). | "The last 30 days" is what a person reads; unmeasured days are never shown as fine. |
| Budget smaller than one day | Refused at config check below `RETENTION_MIN_BYTES` (320 MiB, measured in round 2a, D1 rule 3). At run time (more paths, a larger profile) protected days stay over the budget; the report and `check` show `f_retention_over_budget` (new `Msg`, EN and UK) with the size of the protected data. | Today's data is never deleted (0326 scenario 2). The person sees why the budget is not met. |
| Data dir holds two sessions | One pass over all sessions, oldest day first (D2). Only the lock holder deletes; the live session's protected days stay. A reader (CLI, web) that finds a listed file gone treats that day as not kept, not as an error. | One writer per data dir (`.lock`). A per-session budget would not bound the disk. |
| Pi, 256 MB (ROADMAP §9) | The limit is `MemoryMax=256M` of the service (D5 rule 1). Analysis window 7 days (about 65 MB before collectors), 3 days when `MemTotal` is below 384 MiB (D5 rule 1, owner Q1), rebuilt after the old analyzer is dropped; summary builds and catch-up run one at a time on the same low-priority queue (D5 rule 8); the pass holds only a file list. Stated bound in D5 rule 7, measured with collector streams. A Pi with 256 MB total RAM reports about 230 MB `MemTotal`, so it gets the 3-day window. | Bounded by the window, not by the session length; one heavy job at a time. |

## Consequences

* Good: no retention key = today's behaviour; golden files do not change.
* Good: one budget for the whole data dir: a canary on a Pi cannot fill its card.
* Good: months of statistics from small daily summaries (about 2 KB per day).
* Good: the memory bound holds without 0238, so results do not change.
* Good: an incident cut by retention uses the existing ADR 0011 mark; no new analyzer value.
* Bad / cost: in continuous mode the web report covers at most 7 days; longer only in summaries.
* Bad / cost: three new `Msg` codes, one new event kind, one report field, one new file kind.
* Bad / cost: a forward clock step delays age deletion by 24 h and a new boot slows it for 24 h
  (at most 2 days); an unsynced clock stops it (shown by `f_retention_age_waits`). After 24 h of
  stable sync an old data dir reaches the age limit in hours (10 days per pass).
* Bad / cost: one more small file, `<data_dir>/.retention-state.json`.
* Bad / cost: daily summaries are also written with retention off (D1 rule 2); the catch-up after
  the upgrade takes about 2.5 h for 30 days.
* Bad / cost: the window rebuild costs a 7-day load once per day (about 6 s on the Docker VM of
  ROADMAP §9, 3 to 6 times more on a Pi), on the low-priority queue.
* Bad / cost: unread bundles can stay over their share until the budget or 365 days remove them.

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

## Owner decisions (2026-12-08)

* Q1. Analysis window: 7 days (`ANALYSIS_WINDOW_DAYS`); 3 days (`ANALYSIS_WINDOW_SMALL_DAYS`)
  when `MemTotal` is below `SMALL_RAM_MAX_BYTES` (384 MiB, about 256 MB total RAM). Rule: D5
  rule 1. Months come from daily summaries.
* Q2. Packaged config (`packaging/linkwatch.toml`, new installs only; `dpkg` keeps an edited
  config): `[storage.retention]` with `max_age_days = 30` and `max_bytes = 1073741824`
  (1 GiB). The code default stays off (D1 rule 2), so every old config keeps today's
  behaviour. The packaging file is changed in round 2a by its owner.
* Q3. Unread bundles go last (D3 step 4.4: only `max_bytes`, after all unprotected days and all
  read bundles; never by share or free space), with the outer limit
  `UNREAD_BUNDLE_MAX_DAYS` = 365 (D3 step 4.2, rule 6).
