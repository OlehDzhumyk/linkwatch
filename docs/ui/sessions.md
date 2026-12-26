---
screen: SESSIONS
covers.web: src/web/ui/src/sessions.ts, src/web/ui/src/report.ts, src/web/ui/src/events.ts, src/web/ui/src/evidence.ts, src/web/ui/src/stats.ts, src/web/ui/src/timeline*.ts
enter.web: open #sessions => tab-sessions
---

# Sessions

A person picks a session, reads its report, looks at the timeline, incidents, events,
evidence and statistics, compares 2 to 8 sessions and exports a report.
Layout: [UI-DESIGN.md](../UI-DESIGN.md) §4.2.

## States

Demo: any scenario. The report needs the demo data fix of [README.md](README.md).

- SESSIONS-list: "Live" is first, then past sessions; on a narrow page only the list shows first.
- SESSIONS-report: the report of the chosen session, with the export menu.
- SESSIONS-analysing: the report is not ready.
- SESSIONS-nodata: the session has no records. No demo data.
- SESSIONS-error: the report or the timeline did not load; a retry button shows. No demo data.
- SESSIONS-compare: the compare panel (loading, result, failed). Demo `healthy` serves a result.
- SESSIONS-evidence: saved bundles, empty or failed. The demo does not serve them.
- SESSIONS-statistics: day, week, month, all; loading or failed. The demo does not serve them.

## Scenarios

### Session list

- SESSIONS-S1 On a narrow page the list shows first; a tap on a session opens its report, and "← All sessions" goes back.
  by hand: web ccd1d162
- SESSIONS-S2 When the data is stale, the "Live" row loses its colour.
  test: web checkStaleSessionRow
- SESSIONS-S3 A session with a minute or more not measured says which share it measured, in the list and in the report.
  test: web checkReportCoverage

### Comparison

- SESSIONS-S4 "Compare" is off until two sessions are ticked; then it shows them side by side.
  by hand: web ccd1d162
- SESSIONS-S5 The table marks a session with a polluted observer "not ranked", shows "–" for no time span, and keeps the count of observer incidents.
  test: web checkPrintedDbm
- SESSIONS-S25 The comparison says "Network match confirmed" only when each pair of sessions proves it. When the weakest pair is only likely, it says "probably from the same network" with the reason of that pair.
  also: rust only_pairs_that_are_all_the_same_confirm_the_network (`crates/lw-core/src/compare_tests.rs`)
- SESSIONS-S21 A comparison never ranks a point with outages that a missing signal left unclear as best or worst, and names its missing signals (platform-signals.md §6).
  not built: web
  decision: 0405
  waits: task 0632 comes first (owner 2026-12-23)

### Report

- SESSIONS-S6 The canary line says healthy, unknown, or not healthy with its reason, in both languages.
  test: web checkCanaryMark
- SESSIONS-S7 The availability number is that of the worst measured path, and the tile names that path.
  test: web checkAvailability
- SESSIONS-S8 A session younger than a minute says "The report appears after the first minute of measurements."; an old session with no records does not.
  test: web checkNoDataText
- SESSIONS-S9 A report or a timeline that does not load shows an error with "Try again", never "Analysing the session…" with no end.
  test: web fs_f06_api_errors_show_an_error_with_retry
- SESSIONS-S10 "Export" gives the report as Markdown and as JSON.
  by hand: web ccd1d162
- SESSIONS-S22 When the computer could not read some signals, the report says what is limited and names them; a value that was not read never shows as 0 (platform-signals.md §4.3).
  not built: web
  decision: 0405
  waits: tasks 0655, 0659 and 0632 come first (0629)
- SESSIONS-S23 An outage that a missing signal leaves unclear shows as not attributed, with a hint of what would change it (platform-signals.md §4.2, §4.4).
  not built: web
  decision: 0405
  waits: tasks 0655, 0659 and 0632 come first (0629)

### Timeline and incidents

- SESSIONS-S11 A drag on the timeline zooms it; the incident list shows only the shown time, and "Reset zoom" goes back.
  by hand: web ccd1d162
  also: web checkReportTotal (the count of a zoomed list)
- SESSIONS-S12 A tap on an incident marks it on the timeline.
  by hand: web ccd1d162
- SESSIONS-S13 When old data was deleted, the list starts with that date, and a cut outage says "before" the time and a lower-bound length.
  test: web checkKeptFrom
- SESSIONS-S14 A list that is cut says so ("100 of 120") and never says that older incidents do not exist.
  test: web checkBrushOnCutList
  also: web checkReportTotal (the count)
- SESSIONS-S15 An outage that only one path saw says that the router itself is not excluded.
  test: web checkOnePathRow

### Events

- SESSIONS-S16 Each event is one short line in the UI language; a change code of a newer version shows as its code. Seven kinds have no words yet and show only their code: `manager`, `public_addr`, `reader_state`, `radio_notice`, `router_facts`, `late_reply`, `reply_ttl`.
  test: web checkEventKinds
  also: the test does not have these seven kinds.
- SESSIONS-S24 A change of the signals is a line in words in the event list, in both languages (task 0631, platform-signals.md §3.2).
  not built: web
  decision: 0405
  waits: task 0629 comes first (0631 depends on it)

### Evidence

- SESSIONS-S17 The bundle list of the chosen session fills when the page opens, with no tap.
  test: web checkEvidenceLoad
- SESSIONS-S18 A bundle list that does not load shows an error with "Try again".
  by hand: web ccd1d162

### Statistics

- SESSIONS-S19 The statistics load when the page opens and every 5 minutes; a failed refresh keeps the shown numbers.
  test: web checkRefreshFailureKeepsNumbers
  also: web checkFirstLoad, checkOneTimer
- SESSIONS-S20 When a day has more outages than it lists, the network downtime says "at least".
  test: web checkStatsBound

## Must not happen

- SESSIONS-N1 A guest sees an address of the router or of the device in an event line.
  test: web checkGuestRows
- SESSIONS-N2 A path that was never measured (a cable never plugged in) lowers the availability.
  test: web checkAvailability
- SESSIONS-N3 For a polluted session, the canary line says that the network is not blamed.
  test: web checkCanaryMark
- SESSIONS-N4 A late answer for an old statistics period replaces the chosen one.
  test: web checkLastChoiceWins
- SESSIONS-N6 A guest reads the name of a place, a session label, or a session id with the point in it. A guest gets neutral ids (`place-1`, `20260301T120000Z`); a name can stay in free text (`docs/LIMITS.md`).
  also: rust no_guest_route_gives_an_address_a_mac_an_ssid_a_mac_form_name_or_the_name_of_a_place, a_guest_opens_each_session_of_its_list
- SESSIONS-N5 Until task 0754, the report of a session with a missing signal names a cause (platform-signals.md §8, owner 2026-12-23).
  not built: web
  decision: 0405
  waits: task 0703 comes first (0632 depends on it)
