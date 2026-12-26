# Canary mark, statistics view and digest; removal of `CompareReport.blinds`

Status: sections 1 and 2 are built (0428, 0429). Section 3 is not built: its task 0403 is dropped, and `CompareReport.blinds` is still in `crates/lw-core/src/compare.rs`.
Sections 1 and 2 are the contract. Open: what happens with the field of section 3.
Approved by the owner 2026-12-09 (every owner question: answer a, the recommended one; spec pack 0451).
Specs for tasks [0428](../../tasks/done/0428-canary-bad-now-mark.md) (mark),
[0429](../../tasks/done/0429-canary-statistics-view.md) (statistics view and digest) and one item of
[0403](../../tasks/0403-arch-review-14-small-follow-ups.md) (`CompareReport.blinds`).
Source: docs/design/EVIDENCE-AND-CANARY.md sections 3.0 and 3 (step 6), owner answers 3 and 4.

Frame: no new `Verdict`, cause, `Attribution` or finding name. A mark records what a person
felt; the lookup states what the data shows. The statistics view adds numbers from daily
summaries (ADR 0013 D6); it makes no new rule.

## 1. The mark (0428)

### 1.1 How a person makes a mark

| Entry | Form |
|---|---|
| Web UI | "Bad now" button in the Now view; an optional note field; an optional "it started N min ago" (0 to 60) |
| API | `POST /api/mark`, body `{"note": "...", "ago_s": 0}`, both optional; owner role only (a `View` guest gets 403 from the guard, docs/design/web-pairing.md §8; open view gives no POST); body limit 1 KiB |
| CLI | `linkwatch mark [--note TEXT] [--ago SECONDS]`; runs as root or user `linkwatch` |

1. **One intake.** `crates/lw-run/src/mark_intake.rs::accept(request, now) -> Result<Mark,
   MarkRefusal>` checks and records every mark. The web handler sends the request to it on a
   channel. The CLI writes a request file `<data_dir>/marks/in/<random>.json` (atomic); the run
   reads that directory every 5 s (directory entries only, no inotify), accepts each file and
   deletes it. So the CLI works when the web is off.
   - **Directory.** The run creates `marks/in/` at open, as user `linkwatch`, mode 0750. The CLI
     never creates it; when it is absent the CLI says "linkwatch has not run yet" and exits 1.
     So the service can always delete request files.
   - **Request file** (type in `crates/lw-model/src/model/mark.rs`): `{"v": 1, "requested_at":
     "<UTC>", "ago_s": N, "note": "..."}`, at most `MARK_REQUEST_MAX_BYTES` (2 KiB), mode 0640,
     group `linkwatch`. A file that is too large, does not parse, has a higher `v`, or fails the
     checks is deleted with one `tracing::warn` (no text of it in the log) and makes no mark.
   - **Same checks in the CLI.** The note and `ago_s` checks are one function in `mark.rs`;
     `accept` and the CLI both call it, so the CLI refuses a bad note before it writes.
   - **Result for the CLI** (task 0524). The run writes `<request name>.result` beside the request
     (atomic, mode 0640). The CLI waits for it at most `RESULT_WAIT` (7 s), deletes it after the
     read and prints the outcome. Recorded gives exit 0. Merged (the 10 s gap rule compares the
     request times) gives exit 0 only when the other mark holds the asked moment: the time in its
     id is less than `MARK_MIN_GAP_S` from request time - `ago_s`, in whole seconds (task 0604).
     Else, or when the id does not parse, exit 1. The other outcomes give exit 1. When the run took the
     request and gave no result, the CLI says that it does not know the result, exit 1. The run
     deletes a result that nobody took in 60 s.
2. **Time.** `at` = request time - `ago_s`. `ago_s` is 0 to `MARK_MAX_AGO_S` (3600). For a CLI
   file, request time is the time inside the file (same host clock). A file older than
   `MARK_MAX_AGO_S` when the run reads it (the service was down) is accepted with
   `late = true` and no bundle when its window is not on disk.
3. **Note.** Optional. Trimmed, control characters removed, at most `MARK_NOTE_MAX_CHARS` (200)
   characters; longer is refused (400), not cut. An empty note is no note.
4. **Limits.** One mark per `MARK_MIN_GAP_S` (10 s): a second one in that time is refused with
   429 and the id of the first. At most `MARK_BUNDLES_PER_DAY` (50) mark bundles per UTC day;
   after that the mark is recorded and its bundle index entry says `mark_limit`.
5. New `cli.txt` lines only (`mark`, `mark --note`, `mark --note args=1`, `mark --ago`,
   `mark --ago args=1`, `mark --ago default=0`).

### 1.2 What a mark records (additive)

One new `EventKind` variant `Mark`, last in the enum (append-only `crates/lw-model/src/model.rs`).
The note is **not** an `EventKind::Note`: that text is read by prefix (advisor edges,
`crates/lw-sense/src/host.rs:405`), and person text must not reach that reader.

| Field | Type | Meaning |
|---|---|---|
| `id` | string | `m-<YYYYMMDDTHHMMSSZ>-<4 hex>` |
| `at` | time | the moment the person means |
| `source` | `web` \| `cli` | entry |
| `note` | string, optional | the note (1.1 rule 3) |
| `late` | bool, default false | accepted after the service was down |

1. The mark asks for a `mark` bundle (ADR 0018 D2): window `at` - 120 s to `at` + 60 s. The
   bundle holds `mark_id` and `at`, never the note (ADR 0018 D5).
2. **Where the note goes.** Web UI and API responses to the **owner role** only; the CLI for a
   user who can read the data dir; the support pack `admin` only. The server strips `note` from
   `ReportResponse.marks` and `GET /api/marks` for a `View` guest and for an open-view reader
   (web-pairing.md §8; ADR 0017). The Markdown "Marks" table has no note
   column (people share it). Never `isp` or `landlord`, never a bundle, alert or digest.
   Test (0427/0428): a planted note is absent from the guest and open-view API answers, the
   Markdown, the `isp` and `landlord` packs and every bundle; present for the owner.

### 1.3 The lookup "what linkwatch saw at the mark"

One pure function `crates/lw-core/src/analyze/marks.rs::mark_match(at, report) -> MarkMatch`.
It reads the report and calls the 0435 rule `crates/lw-core/src/verdict/canary_health.rs` with
the report input; it changes no verdict.

**"Not healthy at `at`"** = any of these named facts, all already in the session or report:
(a) a `HostAlert` event (a point event; it has no clear) from `HOST_NEAR_BEFORE_S` (30 s)
before `at` to `HOST_NEAR_AFTER_S` (15 s) after `at` (the analyzer's near window,
`crates/lw-core/src/analyze/stages/windows.rs:7-9`; same words in ADR 0018 D2 rule 3);
(b) a tick with `host_stalled` within `MARK_NEAR_S` of `at`; (c) readiness `NO-GO` recorded at
the start of the run that holds `at` (0435 readiness event); (d) Observer Trust `polluted` in
the report. Fact (d) is for the whole report, so in a polluted session every mark is
`canary_not_healthy`, as the 0435 report rule says for every answer.

| Order | Outcome | When | Text (`Msg`, EN; UK in the locale files) |
|---|---|---|---|
| 1 | `not_measured` | `at` is in a monitor gap or outside the session | `mk_not_measured`: "linkwatch did not measure at this time." |
| 2 | `canary_not_healthy` | the 0435 report health mark is not healthy at `at` | `mk_canary_not_healthy`: "linkwatch cannot judge this time: canary not healthy ({reason})." |
| 3 | `in_incident` | `at` is inside an incident | `mk_in_incident`: "This time is inside incident {start}, {where}." |
| 4 | `near_bad` | a bad tick within `MARK_NEAR_S` (30 s) of `at` | `mk_near_bad`: "linkwatch saw a short fault {n} s from this time." |
| 5 | `no_fault` | none of the above | `mk_no_fault`: "linkwatch saw no fault at this time." |

1. The first outcome that applies wins. `canary_not_healthy` comes before `in_incident`, so a
   mark never blames the network while the canary is not healthy (0435 rule); the row keeps
   the key of an overlapping incident for the link.
2. `{where}` is the existing headline words of the incident; no new words for a layer.
3. The report lists marks next to incidents (`ReportResponse.marks`, new optional field;
   Markdown table "Marks"); `GET /api/marks?session=<id>` gives the same rows.

### 1.4 A mark that is refused or lost (tasks 0607, 0610)

Rule: `mark` says "recorded" only for a mark that is in the event list (the events file of the
session). The store answers each mark after its line is flushed (`lw_store::Receipt`). The CLI then
looks for the id in the event list itself, so an older service cannot cause a false success. No
file format changed: the result file has the outcomes of task 0524.

| Case | The CLI prints | Exit | Journal | Event list |
|---|---|---|---|---|
| The queue is full | "refused the request, no mark was made" | 1 | "a mark was refused: the record queue of the store is full" | no mark |
| The queue is full, then free | the first command as above; the next one "mark recorded", also within 10 s: a refused mark makes no gap | 1, then 0 | one warning | the second mark |
| The disk is low (`events_only`) | "mark recorded" | 0 | the warning of the disk mode | the mark; its bundle entry says `disk_mode` |
| The disk is full (`stopped`), or the write fails | "refused the request, no mark was made" | 1 | "a mark was not written to the event list" | no mark; `disk_pressure` and `dropped_records` as for each record |
| The writer has stopped | "is stopping, no mark was made" | 1 | "made no mark" | no mark |
| Two marks at the same moment, the first refused | the first: refused; the second: "mark recorded", not "merged" | 1 and 0 | one warning | the second mark |
| Two marks at the same moment, the first still on its way to the file | the second waits for the answer about the first: "merged" when it is in the list, else a mark of its own | 0 | as the first | one mark |
| The mark waits for its trigger, the mark task restarts | "mark recorded" (before) | 0 | "task stopped, restarting" | the mark; the store holds the trigger, so the bundle comes at the usual time |
| The same, the session ends (a split, a switch, a stop) | "mark recorded" (before) | 0 | the table below | the mark; a bundle with the lines that are on the disk at the end |
| The CLI goes away before the answer | nothing | - | nothing | the mark; the service deletes the result after 60 s |
| The answer comes after the time limit of the CLI, or the store does not answer in 3 s | "did not say if it made a mark", and: look in the report before a second mark | 1 | "the store did not say in time" (store only) | the mark can be there |
| Older CLI, newer service | the texts of that version; the outcomes are the same, and "recorded" is true | as above | as above | as above |
| The command cannot read a part of the event list | "cannot read the whole event list", and: look in the report before a second mark | 1 | nothing | the mark can be there |
| Newer CLI, older service that lost the mark | "the event list does not have it" | 1 | nothing | no mark |

Limits: the web answers when the queue has the mark, because its handler must not wait for the
disk. A full queue gives 503. A mark of the web that the store then cannot write gives only the
journal line.

What the end of a session does with the bundles that wait (tasks 0607, 0610). First, each trigger
gets a `pending` index entry with a key of its own. Then one job writes the bundles in the background
(`crates/lw-store/src/evidence/jobs.rs`); the close does not wait for it. The process builds one bundle
at a time. The bundles of the open session and of a close go before those of the recovery.

The recovery (`crates/lw-store/src/evidence/closed.rs`) looks for `pending` entries of closed sessions. It
runs in the background when a session opens, and then every 10 min (`EXPIRE_EVERY`). One pass reads the
index of at most 50 sessions (`CLOSED_SESSIONS_PER_PASS`), the newest first. Each next pass
reads the 10 newest again (`NEWEST_PER_PASS`), so a build that failed gets its next try in time, and
then the next 40. After the oldest session the walk starts again. It skips the open session, and a
session whose job still runs. It writes no file in a session that has no `pending` entry.

| Case | Who waits for the job | The bundles |
|---|---|---|
| Split or switch | nobody: the next session opens at once and measures | written in the background |
| Two splits in one minute | nobody | each session has its own job; the jobs build one bundle at a time |
| The open after a split fails, so the run ends | the process, at most 10 s, as at a stop | written; one warning has the number of those that are left |
| The service stops | the service, until 10 s after the request to stop | written; one warning has the number of those that are left, also of closed sessions. The next start writes them |
| The service stops while the recovery runs | the same 10 s | the bundles of the session that ends go first |
| The same session opens again while its job runs | the recovery of the new open, on its own thread; no probe waits | each is written one time |
| Crash or power loss while the window is open | - | lost, with no entry; the mark stays |
| Crash after the `pending` entry | - | the next start writes them, also after a split or a switch |
| Crash while the bundle file is written | - | a `.tmp` file stays; the next start removes it and writes the bundle |
| Crash after the bundle file, before the entry changes | - | the next start finds the complete file and sets the entry to `written`; it writes no second bundle |
| A build fails (a full disk, a write error) | - | `pending`; the next pass of the recovery after the close, or the next open, tries again |
| The index cannot be written when a trigger gets its entry | - | lost; one warning has the number, and no try follows |
| The disk is low (`events_only`, `stopped`) | - | `not_written` with `disk_mode`; when the index cannot be written, `pending` until a later pass can write it |
| An entry is still `pending` 1 h after its window (`PENDING_MAX`) | - | `not_written` with `failed`; not while its build waits or runs. A complete bundle file makes it `written` |
| The folder of the session disappears | - | nothing is written, and no folder is made; the other sessions go on |
| Retention runs at the same time | - | it keeps the days of each `pending` entry that is not older than 1 h, that has a builder, or whose session has a job, also of a closed session |

Limits: a bundle that the recovery writes has no `live` part. An index of a newer format, or a broken
index of a closed session, is not changed, so its entries stay as they are. With more than 50 closed
sessions, a pass comes to an old one later: 200 sessions take 5 passes, about 40 min.

## 2. The statistics view (0429)

### 2.1 Data and the one aggregation

1. Source: daily summaries `<session>/daily/YYYYMMDD.json` of all sessions (ADR 0013 D6). The
   view never reads day files, so it works after retention deleted them.
2. One function `crates/lw-session/src/stats.rs::stats(summaries, period, end) -> Stats`
   adds the numbers. It sums seconds; it never re-classifies. Web, digest and tests call it.
3. **Periods** are whole UTC days, the unit of the summaries: `day`, `week` (7 days ending on
   `end`), `month` (the calendar month of `end`), `all` (the whole kept range). Times of
   outages show in the session's local time; the period edges say "UTC days".
4. **Previous period:** the period of the same length just before. The change is shown only
   when both periods have at least `STATS_MIN_COVERAGE` (50 %) measured time; otherwise "not
   enough data".

### 2.2 What the view shows

| Part | Content | Rule |
|---|---|---|
| Availability per path | 1 - bad / measured, summed over the days | ADR 0013 D6; unmeasured time is never good |
| Days | measured, not measured, incomplete | a day with no summary is "not measured" |
| Outages | where, start, duration, canary health; newest first, at most `STATS_OUTAGES_MAX` (200) then "N more" | rows of the summaries |
| Blame | network, measuring host, inconclusive, canary not healthy (seconds) | existing attribution codes |
| Worst hours | the 3 hours of the day with the most bad seconds | summed `worst_hours` |
| Change | availability and outage count against the previous period | 2.1 rule 4 |

1. **Canary health per outage.** Each outage row of a daily summary gets one new optional field
   `canary`: `{healthy: bool, reason: code}` from the 0435 report rule at summary build, with
   the facts of 1.3 at the outage time.
   An outage with `healthy = false` shows "canary not healthy ({reason})" and its seconds go to
   "canary not healthy", not to network downtime. A row with no `canary` field (a summary
   built before 0435) shows "canary health unknown" and also does not count as network
   downtime (unknown, never good).
2. **Version step.** The daily summary type (ADR 0013 D6; `crates/lw-model/src/daily_summary.rs`,
   owned by 0326 2c) gets `canary` from 0435. When 0435 adds the field after summaries ship,
   it steps `DAILY_SCHEMA_VERSION` to 2, so the catch-up (ADR 0013 D6 rule 2) rebuilds every
   day whose day files still exist (about 2.5 h for 30 days, one job at a time). Older days
   keep v1 and show "canary health unknown". If 0435 lands first, v1 holds the field and no
   step is needed. Other daily fields of this pack: none (the bundle report part is in the
   evidence index, ADR 0018 D2).
3. API: `GET /api/stats?period=day|week|month|all&end=YYYY-MM-DD` returns `Stats` (new ts-rs
   type, new `api-fields.txt` lines). `end` defaults to today while today is in progress and the period that ends today still holds the last summary day, else to that day (so Day shows the last full day, Month on the 1st the last month; `Summaries::default_end`). The change against the previous period leaves the day in progress out. The route uses
   the read rule of the other report routes (`web.view`).
4. A summary with a higher `v` is skipped and counted; the view says "N days in a newer format
   skipped".

### 2.3 Digest (opt-in)

```toml
[alerts]
digest = "off"   # "off" | "weekly" | "monthly"
```

1. Additive key at the end of `[alerts]`, default `off`. New `config-keys.txt` lines:
   `alerts.digest` and its three values.
2. **Channel.** The existing ntfy-compatible sender of `lw-notify` and `alerts.webhook_url`. No
   new channel (owner answer 3). Built only with the `alerts` feature; without it the key
   parses and `check` says "digest needs the alerts feature".
3. **When.** `weekly`: the first time at or after Monday 08:00 local time when the summary of
   the last day of the week exists, or 24 h later at the latest. `monthly`: the same on the 1st.
   One digest per period. State file `<data_dir>/.digest-state.json` (`v`, last period sent),
   so a restart does not send twice. After a long stop, only the newest missed period goes.
4. **Content.** At most 1 KiB, in `alerts.lang` (EN, UK): period, availability per path, outage
   count by where, the longest outage, the canary health line, the change against the previous
   period. No web link: a link holds the LAN address and port, an ntfy topic can be public,
   and no `linkwatch url` command exists today. From `stats()` only; no note, SSID, address,
   point name or journal fact.
5. Task: `crates/lw-run/src/digest_task.rs`; it calls `stats()`; no analysis.

## 3. Removal of `CompareReport.blinds` (0403)

Facts:

1. The field is `crates/lw-core/src/compare.rs:209`, sent only when not empty
   (`skip_serializing_if`), binding `blinds?` in `src/web/ui/src/api/CompareReport.ts:12`.
2. It is filled at one place, `crates/lw-core/src/compare/trust.rs:82` (`no_clean_observer`).
   The same `Msg` (`sb_no_clean_observer`) also goes to `findings` and `findings_msg` by
   `rep.say(msg)` on the next line.
3. No surface reads it: the web UI reads `session_blinds` of the report only
   (`src/web/ui/src/report.ts:160`), the compare Markdown and the pack do not read it.

Change:

1. Delete the field, its doc comment and the push line at `trust.rs:82`. Keep `rep.say(msg)`.
2. Regenerate the bindings (`cargo test`); commit `CompareReport.ts`.
3. Delete the line `CompareReport.blinds` from `testdata/compat/api-fields.txt` (line 82). The
   file header says a line leaves only with an owner decision: owner question 4.
4. Test `m15_two_polluted_observers_give_a_blind_and_no_claim`
   (`crates/lw-core/src/compare_tests.rs:381`): it already asserts the code
   `sb_no_clean_observer` in the findings; replace the JSON `blinds` assertion with "the JSON
   has no `blinds` key". `m15_caution_changes_nothing` stays as it is.
5. No golden change (no golden file holds `"blinds"` of a comparison). A client that read
   `blinds?` gets what it got for every clean comparison: no key.

## 4. Hard cases

| Case | What happens |
|---|---|
| Mark while the canary itself is unhealthy | The mark and its bundle are recorded. The lookup says `canary_not_healthy` with the reason (1.3 order 2), never "no fault" and never a network blame |
| Mark while the service is down | Web: no answer, the UI says "linkwatch is not running". CLI: the request file waits; at start it is accepted with `late = true` |
| Mark at a time with no data | `not_measured`, never `no_fault` |
| Digest when the person turned alerts off | `alerts.enabled = false`: no digest, also with `digest = "weekly"`. `check` says `WARN alerts: digest set, alerts off: no digest is sent`. Not a config refusal |
| Digest with no `webhook_url` | as alerts today: `check` warns; nothing is sent |
| A week with 2 measured days | the digest goes, with "2 of 7 days measured"; no change line (2.1 rule 4) |
| Daily summaries deleted by `daily_max_age_days` | those days are "not measured" in `all` |

## 5. Owner questions

1. **Mark note.** a) Recommended: an optional note of at most 200 characters, shown to the owner
   role and in the `admin` pack only (not to a guest, not in open view, not in Markdown). b) No free text; a pick list (call froze, page slow,
   no internet). Reason for a: task 0428 asks for a note; the rules of 1.2 keep it out of every
   shared output.
2. **CLI path of a mark.** a) Recommended: a request file in the data dir (1.1 rule 1).
   b) The CLI calls `POST /api/mark` with the token file. Reason for a: works with the web off;
   no token in the CLI.
3. **Digest time.** a) Recommended: Monday 08:00 and the 1st 08:00, local time. b) Sunday
   20:00 and the last day of the month 20:00. Reason for a: the summary of the last day exists
   by then.
4. **`CompareReport.blinds`.** a) Recommended: yes, delete the field and its `api-fields.txt`
   line. b) Keep it (an unused field in the 1.0 API). Reason for a: no surface reads it; the
   same message is in `findings_msg`; the 1.0 API freezes what is in it.
