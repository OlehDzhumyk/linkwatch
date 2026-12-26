# Not-measured time and the coverage line (spec for task 0470)

Status: built (0470; a link that nobody read: 0628). Approved by the coordinator under the owner's 2026-12-10 overnight mandate; owner may revert.
"Facts on master" (section 1) is the state before 0470. Sections 2 to 6 and 8 are the contract; sections 7, 9 and 10 (the worker brief) are history. Task: [tasks/done/0470-no-link-not-measured.md](../../tasks/done/0470-no-link-not-measured.md).
Owner answer 2026-12-09: time with no link is "not measured", not up and not down. Availability
is computed over measured time only. A coverage line says how much time was measured and why
the rest was not.

## 1. Facts on master (bd82a63e)

1. The report already leaves wired no-link ticks out of availability:
   `classify::is_no_link_tick` (`crates/lw-core/src/classify.rs:224`) counts them in
   `IfaceReport.no_link_ticks`, not in `ticks`. An absent interface reads `present = false`
   and records `link_down` (`crates/lw-sense/src/link.rs`), so it is a no-link tick too.
2. Observer episodes are also left out of `ticks` and availability
   (`crates/lw-core/src/analyze/stages/iface_report.rs`, `ObserverShare`).
3. Monitor gaps have no ticks; they are only text in `Report.monitor_gaps`.
4. The run summary (`crates/lw-run/src/summary.rs`, `PathTicks`) and the daily summary
   (`DailyPath.measured_s`, `crates/lw-model/src/daily_summary.rs:48`) use the same rule.
5. **So the lab number 99.999 % is most likely the availability of the measured time.** The
   defect: no surface says that about 4 h of the Ethernet path were not measured. The only
   trace is the finding `f_no_link` in ticks ("no link or address for 14400 ticks"). The
   golden session `synthetic-router-reboot` shows the same in small: `eth0` 290 measured
   ticks, 210 no-link ticks, availability 100.000 %.
6. A tick in state `unknown` counts as measured and good (`classify::is_bad`). No golden
   session has such a tick.

## 2. What counts as "not measured"

One pure function, `crates/lw-core/src/classify/coverage.rs::tick_class(role, state,
linked_in_run) -> TickClass`, used by the analyzer ingest and by the run summary. The parts of a
path's time:

| Part | Code | When |
|---|---|---|
| measured | `measured` | a tick that is not one of the rows below (good or bad) |
| no link or address | `no_link` | `is_no_link_tick` is true: a wired path in `link_down` or `no_ip` (cable out, port off, interface absent, no DHCP); a Wi-Fi path in those states before its first link in the run |
| no result | `no_result` | state `unknown` (no probe result yet) |
| observer fault | `observer` | ticks of an observer-origin episode (existing rule, stage `iface_report`) |
| no data | `no_data` | report time with no sample of the path: monitor gaps, the service down, a stopped run |

1. A Wi-Fi path that loses association **after** it had link stays measured and bad: that is
   the Wi-Fi failing (`classify::is_no_link_tick` doc). No change.
2. A path that is not in `interfaces` is not a path: it has no row. There is no "path
   disabled" state in the config today; none is added.
3. `no_result` is new: it moves `unknown` ticks out of the measured time. Today they count as
   good; "unknown, never good" (design 0417) forbids that.
   Task 0628: such a tick is not in the hour rows, the band rows and the own-traffic counts, and
   it does not end an outage. A path with only such ticks in the outage of another path is no
   witness (`platform-signals.md` 5.1, rules 4 and 5). No golden session has one.
4. `no_data` per path = `span_s` - (measured + no_link + no_result + observer) x `tick_s`,
   never below 0, rounded to whole seconds. `span_s` = (`Report.to` - `Report.from`) +
   `tick_s`. So the five parts always add up to the span.

## 3. Availability

1. Formula unchanged: availability = 1 - bad / measured, over measured ticks only. The
   denominator never holds `no_link`, `no_result`, `observer` or `no_data`.
2. A path with 0 measured ticks keeps today's value (100 when it had ticks, else 0) and today's
   findings `f_never_link` / `f_no_addr`. `verdict::unmeasured` (task 0390) unchanged.
   Since task 0628 a path with `no_result` ticks gets `f_not_read` in place of these two, because
   nobody saw that it had no link. `verdict::unmeasured` counts `no_result` as seen time, and its
   headlines are then `nothing_read` and `little_read`.
3. **The number is never shown alone when the path was not fully measured.** Each surface of
   section 5 shows the coverage next to it when the path's not-measured time is at least
   `COVERAGE_NOTE_MIN_S` (60 s, in `crates/lw-core/src/analyze/limits.rs`; reason: below one
   minute the line is noise, and a restart gap is about 10 to 30 s).

## 4. The coverage line (words)

New `Msg` `f_coverage`, one per path with not-measured time of at least `COVERAGE_NOTE_MIN_S`.
It replaces `f_no_link` (that finding counted ticks; the new line gives time and all reasons).
Durations are `H:MM:SS` (language-neutral, exact to the second, also for 10 days: `240:00:00`).
Percent: whole numbers, rounded down, so 99.6 % shows 99 %, never 100 %.

| Lang | Text |
|---|---|
| EN | `{iface}: measured {measured} of {span} ({pct}%). Not measured: no link or address {no_link}, no result {no_result}, observer fault {observer}, monitor not running {no_data}.` |
| UK | `{iface}: виміряно {measured} із {span} ({pct}%). Не виміряно: немає з'єднання або адреси {no_link}, немає результату {no_result}, збій спостерігача {observer}, монітор не працював {no_data}.` |

1. Every part is shown, also 0:00:00: one fixed sentence is easy to translate and to test.
2. Short labels for tables and the web UI (`locale_en.ts`, `locale_uk.ts`):

| Key | EN | UK |
|---|---|---|
| `cov.measured` | Measured | Виміряно |
| `cov.no_link` | No link or address | Немає з'єднання або адреси |
| `cov.no_result` | No result | Немає результату |
| `cov.observer` | Observer fault | Збій спостерігача |
| `cov.no_data` | Monitor not running | Монітор не працював |
| `cov.of_time` | measured {pct}% of the time | виміряно {pct}% часу |
| `cov.tip` | Availability counts only measured time. Time without link, without a result, with an observer fault or without the monitor is not measured: it is neither up nor down. | Доступність рахує лише виміряний час. Час без з'єднання, без результату, зі збоєм спостерігача або без монітора не виміряно: це ні робота, ні збій. |

## 5. Surfaces

| Surface | Change |
|---|---|
| Report (`IfaceReport`) | new field `coverage: Coverage` (section 6), always present |
| Findings, CLI `analyze`, Markdown findings | `f_coverage` instead of `f_no_link` (section 4) |
| Markdown report | new section `## Coverage` after the per-path findings: table `iface \| measured \| no link or address \| no result \| observer fault \| monitor not running \| total \| measured %`; one row per path; always present |
| Web UI report view (`src/web/ui/src/report.ts`) | under the availability KPI, the line `cov.of_time` for the weakest path when the coverage note applies; a "Measured" column in the per-path table with the `cov.tip` hint; the parts in the path detail |
| Web UI session list (`src/web/ui/src/sessions.ts`) | after the availability pill, `cov.of_time` when `SessionEntry.measured_pct` is below 100 and the not-measured time is at least 60 s |
| Run summary `summary.json` (`crates/lw-run/src/summary.rs`) | new optional `measured_pct` and `coverage` (the parts over the run span, first to last tick) of the path that `availability_pct` names, and per path `no_link_s`; `no_result` moves out of measured. The session list shows the coverage of the source of its availability: the report when the web built it, else `summary.json` |
| Daily summary (`DailyPath`) | new optional `no_link_s`, `no_result_s`, `observer_s` (section 6.3) |
| Statistics view and digest (0429) | per path: measured, no link, monitor not running, summed over the days; "not measured" never adds to good or bad |
| Support pack (all audiences, EN and UK) | the coverage sentence under each path row whose not-measured time is at least 60 s; row field `coverage` on those rows only |
| Support pack claim "ISP line is healthy" (`pack_rules::is_healthy_wired`) | also needs measured >= `COVERAGE_MIN_CLAIM_PCT` (50 %) of the span; else no healthy-line claim (the pack shows the coverage sentence) |
| `verdict::headline`, alerts, advisor, live monitor Now view | unchanged |

1. `COVERAGE_MIN_CLAIM_PCT` lives in `crates/lw-core/src/pack_rules/limits.rs`. Reason: the
   statistics view uses 50 % (`STATS_MIN_COVERAGE`) for "enough data"; one value for one idea.
2. The live Now view already shows "no link" for such a path; it shows no availability.

## 6. Format (additive)

### 6.1 Report and web API

`Coverage` (new, `crates/lw-core/src/analyze/coverage.rs`, ts-rs binding
`src/web/ui/src/api/Coverage.ts`):

| Field | Type | Meaning |
|---|---|---|
| `span_s` | integer | report time of the session (2.4) |
| `measured_s` | integer | measured ticks x `tick_s` |
| `no_link_s` | integer | no-link ticks x `tick_s` |
| `no_result_s` | integer | `unknown` ticks x `tick_s` |
| `observer_s` | integer | observer ticks x `tick_s` |
| `no_data_s` | integer | the rest (2.4) |

1. `IfaceReport.coverage` and `ReportIface.coverage` with `#[serde(default)]`.
   `IfaceReport.no_link_ticks` stays (a field leaves only with a version step).
2. `SessionEntry.measured_pct` and `SupportPointRow.coverage`: optional, absent for a
   `summary.json` written before this change.
3. New `api-fields.txt` lines only. Regenerate the bindings (`cargo test`) and commit them and
   `dist`.

### 6.2 Session lines

No change. No new event, no new sample field.

### 6.3 Daily summary

`DailyPath` gets `no_link_s`, `no_result_s`, `observer_s`: `Option<f64>`, `#[serde(default,
skip_serializing_if = "Option::is_none")]`. No step of `DAILY_SCHEMA_VERSION`: a new optional
field (CONTRACTS.md rule). A day built before the change reads `None`: the statistics view says
"not measured: reason unknown" for its unmeasured time, never good. `measured_s` changes
meaning only for `unknown` ticks (2.3); no golden or compat file has one.
`testdata/compat/daily-v2.json` stays valid; add one compat file `daily-v2-coverage.json`.

## 7. Golden fixture effect

| File | Change | Why |
|---|---|---|
| every `snapshot.json` and `snapshot-reclassified.json` (6 sessions, 12 files) | each `ifaces[]` entry gains `coverage` | new report field (6.1) |
| `synthetic-router-reboot/snapshot*.json` | `findings` and `findings_msg`: the `f_no_link` entry of `eth0` (210 ticks) becomes `f_coverage` (measured 0:04:50 of 0:08:20, 58 %; no link 0:03:30) | section 4 |
| `synthetic-router-reboot/pack-hashes.txt` | every row changes | coverage sentence and row field for `eth0` (210 s not measured >= 60 s); the healthy-line claim stays (58 % >= 50 %) |
| other `pack-hashes.txt` | none | no path has 60 s or more not measured: `upgrade-v0.13.0` has an 11 s gap; `frozen-v0.13.0` and `synthetic-dual-path` have 7 s of observer ticks on `wlo1` (to be confirmed by the worker) |
| every `expect.json` and `expect-reclassified.json` | none | they hold no availability and no finding (`summarize` in `crates/lw-session/src/analysis_tests/golden_tests.rs`) |
| `availability_pct` in any golden file | none | no golden session has an `unknown` tick (section 1 fact 6) |
| `testdata/golden/local-*` (not in git) | expected: `coverage`, and `f_coverage` where a path had 60 s or more not measured | the worker lists each in the golden explanation, with numbers only |

Any other golden diff is a defect of the branch.

## 8. Hard cases

| Case | What happens |
|---|---|
| Lab case: Ethernet, about 4 h without link in a long session | availability over measured time as today; `f_coverage` names about 4:00:00 "no link or address"; Markdown, web and pack show it |
| Session with only no-link time on a path | 0 measured; `f_never_link` or `f_no_addr` as today, plus `f_coverage` (0 % measured) |
| Session with only no-result time on a path (task 0628) | 0 measured; `f_not_read`, plus `f_coverage`; headline `nothing_read` when no path measured |
| Wi-Fi drops association after it had link | measured and bad, as today (not "no link") |
| Wi-Fi never associated in the run | `no_link` for all its ticks, as today |
| Service stopped 2 h inside the session | `no_data` 2:00:00 on every path; the existing gap text in `monitor_gaps` stays |
| Clock step forward | the step shows as `no_data`; the `ClockJump` event explains it (no change) |
| Daily summary from an older build | no `no_link_s`: "reason unknown" in the statistics view |
| Tick jitter (a tick of 1.02 s) | `no_data` is the rest after the counted ticks, rounded, never below 0; a test pins a session with jitter |

## 9. Files that task 0470 owns

- `crates/lw-core/src/classify.rs` (one `mod`), `crates/lw-core/src/classify/coverage.rs` (new)
- `crates/lw-core/src/analyze/coverage.rs` (new), `crates/lw-core/src/analyze/mod.rs`
  (`IfaceReport.coverage`), `crates/lw-core/src/analyze/accs.rs`,
  `crates/lw-core/src/analyze/ingest/record.rs`, `crates/lw-core/src/analyze/stages/iface_report.rs`,
  `crates/lw-core/src/analyze/detect.rs` (`f_coverage`), `crates/lw-core/src/analyze/markdown.rs`,
  `crates/lw-core/src/analyze/limits.rs`
- `crates/lw-core/src/pack_rules/faults.rs`, `crates/lw-core/src/pack_rules/limits.rs`
- `crates/lw-run/src/summary.rs`, `crates/lw-run/src/summary/tests.rs`
- `crates/lw-model/src/daily_summary.rs`, `crates/lw-session/src/daily.rs`
- `crates/lw-web/src/api/report_types.rs`, `crates/lw-web/src/api/sessions.rs` (`SessionEntry`)
- `crates/lw-support-report/src/points.rs`, `crates/lw-support-report/src/render/tables.rs`,
  `crates/lw-support-report/src/facts.rs`, `crates/lw-support-report/src/i18n.rs`
- `src/web/ui/src/report.ts`, `src/web/ui/src/sessions.ts`, `src/web/ui/src/locale_en.ts`,
  `src/web/ui/src/locale_uk.ts`, `src/web/ui/src/api/**` (generated), `src/web/ui/dist/**`
- `testdata/golden/*/snapshot*.json`, `testdata/golden/synthetic-router-reboot/pack-hashes.txt`
  (only the entries of section 7), `testdata/compat/api-fields.txt` (new lines),
  `testdata/compat/daily-v2-coverage.json` (new)
- `crates/lw-session/src/stats.rs` and its UI only if 0429 is on master first
- `CHANGELOG.md`, `tasks/done/0470-no-link-not-measured.md`

## 10. Rejects for the 0470 worker

The reviewer returns the branch when any of these is true:

1. A new `Verdict`, cause or `Attribution`, or any change of `verdict::headline` output.
2. No-link, no-result, observer or no-data time enters the denominator of availability, or
   counts as good or bad anywhere (also in the statistics view and the digest).
3. **The lab case has no failing test first.** A fixture or table row: a wired path with
   14 400 `link_down` ticks (carrier false) and 86 400 measured ticks with 1 bad tick gives
   availability 99.999 % **and** a coverage of 85 % with no link 4:00:00. On the base the
   coverage part fails. If the worker finds that the base counts the no-link ticks as
   measured, that is a second defect: fix it with its own failing test, and say so.
4. A surface of section 5 shows availability of a path with 60 s or more not measured and no
   coverage next to it.
5. A golden diff outside section 7, or a section 7 diff without its line in the golden
   explanation (`Golden-change:` trailer).
6. A removed or renamed field (`no_link_ticks` stays), a version step, a new config key or CLI
   flag.
7. Ukrainian text that is not natural Ukrainian, or a Russian word or form.
8. A second copy of the tick-class rule (the run summary and the analyzer both call
   `tick_class`).
9. Percent rounded up to 100 % when time was not measured.

## 11. Decisions (coordinator, owner may revert)

1. **`unknown` ticks.** a) Chosen: not measured (`no_result`). b) Keep them measured and good.
   Reason: "unknown, never good" (design 0417); no golden session has one, so no number changes.
2. **Observer time in the coverage line.** a) Chosen: shown as a part of not measured.
   b) Leave it out. Reason: it is already out of availability; without it the parts do not add
   up to the span and the reader cannot check the sum.
3. **Wi-Fi association loss after link.** a) Chosen: stays measured and bad. b) Not measured.
   Reason: it is the Wi-Fi failing (existing rule); the analyzer is frozen; the lab case was
   Ethernet.
4. **`f_no_link`.** a) Chosen: replaced by `f_coverage`. b) Keep both. Reason: two lines for one
   fact, and the old one counts ticks, not time.
5. **When the coverage shows.** a) Chosen: in the report data and the Markdown table always; in
   findings, the web KPI line, the session list and the pack from 60 s not measured.
   b) Always everywhere. Reason: a gap of a few seconds after a restart must not make noise;
   the table keeps the full numbers.
6. **Duration format.** a) Chosen: `H:MM:SS`. b) Words ("3 h 50 min" / "3 год 50 хв").
   Reason: one format for all languages, exact, no plural forms in the message args.
7. **Healthy-line claim in the pack.** a) Chosen: needs 50 % measured. b) No change.
   Reason: a wired path measured for a short part of the session must not tell a provider
   that the line is healthy.
8. **Daily summary.** a) Chosen: optional fields, no version step. b) Version step 3 and a
   rebuild. Reason: additive by the CONTRACTS.md rule; older days say "reason unknown".
