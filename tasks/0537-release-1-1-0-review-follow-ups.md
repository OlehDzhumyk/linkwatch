---
id: 0537
title: "Web UI: the open findings of the backlog triage (0595)"
status: todo
priority: p3
size: m
depends: 0599
branch:
---

## Why

Release reviews of v1.0.0..40f17ba1 (2026-12-16, Opus: quality and architecture) found no code must. Task 0595 moved the Rust boxes to 0598, 0599 and 0488, and the open web UI boxes of 0271, 0516, 0533 and 0538 here.

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the channel rule is in `crates/lw-model/src/radio.rs`; `gap_s` is at `format.ts:332`. The words of `manager` and `public_addr` are a box of 0767: do them there. The field `coverage_limits` comes from 0599 first.

## Done when

- Moved to 0598: D-Bus match rules name their sender (`crates/lw-sense/src/managers/mod.rs`): a signal from another local user stores no event.
- Moved to 0598: `push_of` does not parse free note text (`crates/lw-run/src/host_push.rs`): one typed form, or one constructor and parser pair in lw-sense.
- [ ] The web UI has EN and UK text for the `manager` and `public_addr` events and for the new host alert kinds (`events.ts`, `format.ts`), or shows them as detail only. (The event kinds are also a box of 0767: do them there.)
- Moved to 0598: Push dedup `Told` is read when the session dir is set (`observer.rs`).
- Moved to 0599: Stats: a day without a summary just after UTC midnight is not `not_measured`.
- Moved to 0598: `manager` health: only a successful Ping reply counts as seen.
- Moved to 0598: `alert_test::scrub` does not replace every `/` when the URL path is `/`.
- Owner item, moved to 0516: Measure on lab: ticks per day with `scan_external`; if many, external scans are a Weak suspect (spec first).
- Moved to 0488: Subtraction: one finder for MAC-form names; `until_stop` next to `sleep_or_stop`; `Ctx::session_dir()`; `PathState::is_good`; `LinkState::is_up`; one `read_u64`; delete `ScanTracker::state`; delete `lw-sense/src/tunnel.rs`; `ManagerEvent::gap`; delete `set_mut` test shim.
- Moved to 0598: neon C f1 (CONFIRMED, for 1.1.1): `MAY_BE_ABSENT` in `crates/lw-run/src/session_choice.rs` lacks `/targets/stun` (equals `[]`): an upgrade from 1.0.0 with a default config splits the running session. A test: the 1.0.0 stored config and the 1.1.0 default config are `same_measurement`.
- Moved to 0598: neon C f2 (CONFIRMED): `compress_settled` in `crates/lw-store/src/writer/clock_step.rs:54` checks `is_step(l.day, today)` one way only: a future-day file closed plain by `end_clock_step` is never compressed during the run.
- Moved to 0274: neon C f3 (CONFIRMED): downgrade to 1.0.0 maps the 5 new `HostAlertKind` values to `Other`, which 1.0.0 counts as canary failure (`daily_canary.rs`, `evidence/marks.rs`). Add this to the downgrade note of the changelog.

- Listed below: The open items of task 0538 (web UI follow-ups).

Errors and layout
- [ ] A language switch redraws the failed state of the Statistics panel in the new language (`stats.ts`, `refreshStats`) (0538 f1).
- [ ] The outage table of the Statistics panel scrolls inside its box; no horizontal page scroll at phone width (`stats.ts:66-69`) (0538 f2).
- [ ] A language switch after a failed `/api/report` keeps the error banner and Retry (`report.ts`, `renderReport`) (0538 f3).
- [ ] The evidence detail shows words, not the raw `template`, `attribution` and `confidence` codes; `refreshEvidence` redraws its failed and empty states (`evidence.ts`) (0538 f4).
- [ ] All 13 `HostAlertKind` values have English and Ukrainian words (`format.ts`, `ev.host_alert`) (0538 f5).

Wrong or contradicting text
- [ ] A live security event reloads the report headline (`live.ts:205-216` reloads only on a state or verdict change) (0263 item 2).
- [ ] The header pill and the hero do not contradict each other: now the pill can say "All OK" above an amber evidence hero (`cards.ts:22`, `now.ts:117`) (0263 item 6, 0271 item 7).
- [ ] A start event with `gap_s` 0 does not show "0s after the previous run" (`format.ts:328`) (0506 r1 f3).
- [ ] The report shows the `coverage_limits` of task 0599. The comparison uses `m.cp_not_ranked`; `cmp.not_ranked` is deleted (`sessions.ts:127`) (0403).
- [ ] The comparison prints a signal of -67.4 dBm with the rule of the support pack (`sessions.ts:146`, `status.ts:72-80`) (0533 f5).
- [ ] `freqToChannel` (`format.ts:72-79`) knows 5935 MHz and the 4.9 GHz channels, as `crates/lw-model/src/model/radio.rs:4-13` (arch review C f10).

Units, names and phone (0271)
- [ ] Ukrainian numbers have "мс" and a decimal comma, also on the chart axes (`format.ts:69`, `timeline_draw.ts:89`); the signal axis has its unit.
- [ ] One Ukrainian word for session; `tip.verdict.norm` does not repeat "Норма:".
- [ ] The System card shows the point name, not its id (`system.ts:93`).
- [ ] On a touch screen the hints say "Tap" (`live.tl_hint`, `wifi.spec_hint`).
- [ ] The map colour of a measured room does not look like a good result (`style.css:649,669`).
- [ ] "Switch point" does not preselect the current point (`measure.ts:50`).
- [ ] Owned files: `src/web/ui/src/**`, `src/web/ui/index.html`, `src/web/ui/style.css`, `src/web/ui/test/**`, `src/web/ui/dist/**`, `CHANGELOG.md`, `tasks/0537-*.md`

Not owned: `src/web/ui/src/wifi.ts` (task 0548) and `src/web/ui/src/api/**`.
- [ ] From 0529: "джитер" has one spelling in `locale_uk.ts`; the dash is right; dist is rebuilt.
- [ ] From 0529 (review 0520 r1 f1, f2, f4): in a build without `alerts`, `check` does not say that pushes go out. The Ukrainian check texts say "сповіщення". The test push text (`crates/lw-run/src/alert_test.rs`) comes from locale keys, with no literal backticks.

## How to check

`npm ci --ignore-scripts && npm run check && npm run build` from the repo root; commit `dist`. The checks of AGENTS.md "Verifying". Check phone width.
