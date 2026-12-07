---
id: 0364
title: "The live view shows when the host stall mark is set"
status: doing
priority: p2
size: s
depends: 0343, 0365
branch: t3/w7-alerts
---

## Why

0343 reviews r2 and r3 (Opus and gemini-4-neon). `OverrunHold` sets a host-stall mark, but the
mark reaches only the outage alert. `LiveVerdict` and the live snapshot have no field for it. So
the web live view and the headline show a plain layer verdict (for example RouterProblem after
more than `MAX_HELD_OVERRUN_TICKS` late ticks in a confirmed outage, rule 1) while the host is
stalled. A person reads a network fault where the measuring host is to blame.

## Done when

- [x] Decide (Opus): the mark as a field on the live verdict, or the shown verdict becomes
      inconclusive while the mark is set. Record it here.
      Owner approved option (a) and Q1-Q3 as recommended (2026-12-07).
- [x] The live snapshot, web live view (`locale_en.ts`, `locale_uk.ts`) and headline say that the
      host stalled. A test fails when the mark is set and the live view shows no caveat.
      (`verdict/tests/live_host_stall.rs`, `stall_tests/views.rs` H1-H5b, I2,
      `the_live_headline_and_status_carry_the_one_path_caveat_of_the_monitor`,
      `a_failing_live_verdict_with_the_stall_mark_names_the_host`.)
- [x] ts-rs bindings and UI `dist` committed if the API type changes.
- [ ] The review is recorded.

## Design (Opus, 2026-12-07)

Base 0cc2996 (after 0343 and 0365). Values as task 0343: d = 3, settle = 4, cap = 9,
`MAX_HELD_OVERRUN_TICKS` = 5, clear_after = 5, `min_outage_s` = 10; rows start after `OK x10`.

### Decision

Option (a) with a stall view: `LiveVerdict` gets the field `host_stalled` (the stall mark of
the same tick). The shown verdict does not change. Every live surface that shows a *failing*
verdict with the mark shows the **stall view**: the title says that the measuring host stalled
(tone `warn`, not `bad`); the layer is only named in the sentence as "not confirmed".

### Reason

1. (b) changes the alert input. With `Unknown` (the only value near "inconclusive"; `Verdict`
   has no inconclusive value) R20 sends no `outage:wifi_problem:host_stalled` alert, the recovery
   logic sees a verdict change, and `verdict_since` / `outage_since` start again at each mark
   change. Invariant 3 breaks.
2. (b) emits a `verdict_change` event at each mark change, and it loses the layer that the owner
   kept in R20 (rule 28: the pin keeps the held layer).
3. (b) with `Unknown` is worse in the headline: rule 1 treats `Unknown` as no live verdict, so the
   headline falls back to the report layer, which can be a network layer.
4. Plain (a), a caveat sentence only, keeps the title "Router problem" in the `bad` tone in the
   header pill, the hero and the session list. A person reads a network fault (Invariant 1).
5. A field on `LiveVerdict` follows ADR 0010 / task 0317: the verdict and its caveat travel in one
   value from the tick to every surface, so the alert, the headline and the web cannot disagree.

### Rules for the code step

1. `LiveVerdict.host_stalled` = `OverrunHold::host_stalled()` after the hold, set in
   `VerdictTrack::step` only. `verdict_of_tick` sets `false`. The hold never reads the field.
2. The field is the raw mark, so it is the same fact as `AlertGate::HostStalled` (one source). A
   proptest line in `verdict_track_props.rs`: `step.live.host_stalled == (gate == HostStalled)`.
3. One surface rule, in `lw-model`: `LiveVerdict::host_stall_caveat()` = `host_stalled` and the
   verdict is failing (not `AllOk`, not `Unknown`). `LiveSnapshot::host_stall_caveat()` calls it.
   No surface reads the raw field.
4. The verdict change (`change`, `since`, the event) compares `.verdict` only, as now. A mark
   change is no verdict change: no event, and the alert time does not start again (Invariant 3).
5. The stall view wins over the one-path caveat in the sentence (one sentence; "not confirmed as a
   network fault" already covers "the router is not excluded"). The advisor keeps its
   `verdict_one_path` item (another fact).
6. `verdict::headline`: when `live.host_stall_caveat()`, the layer sentence and the one-path
   sentence become code `live_host_stalled` with arg `layer` (`Verdict::as_str`).
   `Headline.verdict` stays the layer, so the hero `agrees` check still compares the layer.
   `evidence::before_layer` (other network, DHCP change) keeps its place before it: that evidence
   does not come from the late probes. Add the code to `CODES`.

### Surface texts

| key | EN | UK |
|---|---|---|
| title: header pill, hero, session list, report tab (`headline.live_host_stalled`) | Measuring host stalled | Вимірювальний пристрій гальмує |
| hero sentence `hero.host_stalled`, `vc.live_host_stalled` (`{layer}` = `verdictLabel`) | The measuring host ran late, so its probes can have timed out on the host. The paths show: {layer}. This is not confirmed as a network fault. | Вимірювальний пристрій запізнювався, тому його проби могли не дочекатися відповіді через сам пристрій. Шляхи показують: {layer}. Збій мережі не підтверджено. |
| headline `text` (Rust, `{layer}` = `as_str`) | The measuring host stalled; its probes can have timed out on the host. The paths show {layer}, not confirmed as a network fault. | (support pack i18n) Вимірювальний пристрій гальмував; його проби могли не дочекатися відповіді через сам пристрій. Шляхи показують «{layer}», але збій мережі не підтверджено. |
| advisor `verdict_host_stalled` (warn, category `observer`), title | Measuring host stalled: the live verdict is not confirmed | Вимірювальний пристрій гальмує: поточний висновок не підтверджено |
| evidence | The ticks of the measuring host started late or ran long; the live verdict {verdict} can come from the host. | Виміри пристрою починалися із запізненням або тривали задовго; поточний висновок {verdict} може бути спричинений самим пристроєм. |
| rec | Reduce the load on the measuring host (CPU, disk, power saving). The verdict is confirmed after a few ticks on time. | Зменште навантаження на вимірювальний пристрій (процесор, диск, енергозбереження). Висновок підтвердиться після кількох вчасних вимірів. |

The advisor item takes the place of `verdict_<layer>` while the caveat holds.

### Views per tick

- **L(x)**: the layer view, as today: title and tone of `x`, `hero.live.x` / the headline code of
  `x`, advisor `verdict_x`; status `host_stalled: false`.
- **S(x)**: the stall view of layer `x`: status `host_stalled: true`; title "Measuring host
  stalled" (`warn`) in the header pill, hero, session list and report tab; sentence
  `hero.host_stalled` / headline `live_host_stalled` with `layer = x`; advisor
  `verdict_host_stalled` in place of `verdict_x`.
- **A**: `AllOk`, as today, also when the mark is still set (Q3).
- Every row, the support pack: no change (it calls `Basis::headline(None)`: no live verdict).
  CLI `run`: it prints no verdict; its live trace is the `verdict_change` event (Q1).
- "Alert": unchanged from the 0343 table in every row (Invariant 3); `u` urgent, `hs`
  `:host_stalled`, `rec` recovery, with the tick index.

| # | source | ticks | shown verdict, mark | view per tick | alert |
|---|---|---|---|---|---|
| H1 | R20, weak cap | `WIFI_DEAD x3, STALL x3, [WIFI_DEAD x2, STALL] x10` | WifiProblem from 2; mark (pin) from 12, stays | A 0-1; L(wifi_problem) 2-11; S(wifi_problem) from 12 | hs `outage:wifi_problem:host_stalled` @12; no u |
| H1b | R13, long stall in a confirmed outage | `DEAD x5, STALL x8, DEAD x20` | RP from 2; mark 10-16, clears @17 | L(RP) 2-9; S(RP) 10-16; L(RP) from 17 | hs @12; u @27 |
| H2 | R9, window cap, then pin, then AllOk | `[STALL x3, OK, OK] x6, STALL x3, DEAD, OK x10` | AllOk 0-8; RP and mark 9-35; AllOk from 36; mark clears @37 | A 0-8; S(RP) 9-35; A from 36 (mark set at 36, no caveat) | hs @19; rec @36 |
| H2b | R29, pin, then late AllOk | `WIFI_DEAD x3, STALL x3, [WIFI_DEAD x2, STALL] x2, WIFI_DEAD, LATE_OK x100` | WifiProblem from 2; mark from 12, never clears (all late); AllOk from 18 | A 0-1; L(wifi_problem) 2-11; S(wifi_problem) 12-17; A from 18 | hs wifi @12; rec @18 |
| H3 | 0363 flapping (known defect) | `DEAD x5, [STALL, DEAD, OK, DEAD, OK] x10` | RP from 2; mark from 19 (cap), never clears (task 0363 text, not traced again) | L(RP) 2-18; S(RP) from 19 to the end | no u; hs @19 (`outage_since` = 2, so long enough at once; traced from the 0363 text) |
| H4a | stall, paths up | `LATE_OK x20` | AllOk; no mark (L3 shows a good verdict: no mark) | A on every tick | none |
| H4b | stall, probes time out on the host | `STALL x6, OK x10` | AllOk 0-4; RP and mark from 5; AllOk from 8; mark clears @10 (traced by hand) | A 0-4; S(RP) 5-7; A from 8 | none (RP lasts 3 s < 10 s) |
| H5 | one-path session, R20 shape | one path (`wlo1`): `UP1 x3, STALL x3, [UP1 x2, STALL] x10`; `UP1` = gateway answers, internet dead | UpstreamProblem, `one_path`, from 2; mark from 12 (by analogy with R20; the code step adds the row) | L(upstream_problem) with `hero.one_path` / `single_upstream` 2-11; S(upstream_problem) from 12, no router caveat in the sentence; advisor `verdict_host_stalled` and `verdict_one_path` | hs `outage:upstream_problem:host_stalled` @12; no u |
| H5b | one-path session, H4b shape | one path: `STALL x6, OK x10` | SinglePath and mark from 5; AllOk from 8 | A 0-4; S(single_path) 5-7; A from 8 | none |
| I2 | R11, Invariant 2 | `DEAD x5, [STALL, DEAD x4] x10` | RP from 2; no mark | L(RP) from 2; no caveat on any tick | u @12 |
| I2b | R10, Invariant 2 | `DEAD x5, STALL, DEAD x4, STALL, DEAD x20` | RP from 2; no mark | L(RP) from 2 | u @12 |

H3: the stall view on a real on-time outage comes from the 0363 defect (the mark is set and
never clears), not from this design: the view follows the mark. When 0363 changes the mark, H3
changes with it. 0364 does not fix it.

### API and ts-rs

- `lw_model::LiveVerdict`: new field `host_stalled: bool`; new fn `host_stall_caveat()`. Not a
  ts-rs type. About 40 constructor sites (most in tests): give them `host_stalled: false`.
- `StatusResponse` (`crates/lw-web/src/api/live.rs`): new field `host_stalled: bool` =
  `snap.host_stall_caveat()` (caveat-ready, as `router_not_excluded`). Binding
  `src/web/ui/src/api/StatusResponse.ts` changes.
- `ReportResponse`: no type change (a new `verdict_code` value).
- If Q1 = yes: `EventKind::VerdictChange` gets `host_stalled: bool` with `#[serde(default,
  skip_serializing_if = "std::ops::Not::not")]` (CONTRACTS "Session format": a new field with a
  default, no version step). Binding `EventKind.ts` changes. The analyzer reads no
  `VerdictChange`, so A4 and the golden files stay the same.

### Files of the code step

- `crates/lw-model/src/live_verdict.rs` (field, `host_stall_caveat`, tests).
- `crates/lw-run/src/tick/verdict_track.rs` (rule 1), `crates/lw-run/src/tick.rs`
  (`verdict_of_tick`, and the event if Q1), `verdict_track_props.rs` (rule 2),
  `stall_tests/table.rs` and `stall_tests.rs` (rows H1-H5b, I2: assert the caveat per tick),
  `overrun_tests.rs` / `outage_alert.rs` (constructor sites only).
- `crates/lw-live/src/lib.rs` (`LiveSnapshot::host_stall_caveat`).
- `crates/lw-core/src/verdict/mod.rs` and a new `verdict/host_stall.rs` (sentence, `CODES`),
  `verdict/tests` (a test fails when the mark is set and the headline has no stall code).
- `crates/lw-web/src/api/live.rs`, `crates/lw-web/src/demo.rs`, `crates/lw-web/src/api/report_cache.rs`
  (no logic change expected; check).
- `crates/lw-router/src/advice.rs` (`verdict_host_stalled`).
- `crates/lw-support-report/src/i18n/headline.rs` (UK text for the new code).
- `crates/lw-model/src/model.rs` (only if Q1).
- UI: `format.ts` (`HEADLINE` entry `live_host_stalled` -> warn; one helper `liveLabel(status)`
  for every reader of `status.verdict`), `now.ts` (`liveSentence`, `agrees`: the report code is
  `live_host_stalled` exactly when `status.host_stalled`), `cards.ts` (header pill),
  `sessions.ts` (live row), `locale_en.ts`, `locale_uk.ts`, `api/StatusResponse.ts`, `dist`.
- `CHANGELOG.md` `Unreleased`; ADR 0010 addendum (the stall caveat travels in `LiveVerdict`).

### Open questions for the owner

- Q1: the `verdict_change` event (the live event list and the session file). A layer shown at the
  end of the hold (H4b at 5) reads as "AllOk -> Router problem" in the list. Options: (1) add
  the optional field `host_stalled` to the event; the list shows "(host stalled)" and the `warn`
  tone. A mark change without a layer change still has no event. (2) No change: the event list
  is history; the hero, header and headline show the state. **Recommended: (1)**: small,
  additive, no version step, the analyzer does not read it.
- Q2: the title of the stall view. (1) "Measuring host stalled" (`warn`) in place of the layer
  title; the layer only in the sentence. (2) The layer title stays, a caveat sentence below.
  **Recommended: (1)**: (2) keeps a red "Router problem" in the header pill (Invariant 1).
- Q3: `AllOk` while the mark is still set (H2 tick 36, H2b from 18). (1) No caveat: "all paths
  answer" is true whatever the host does. (2) A short note "the host stalled a moment ago".
  **Recommended: (1)**: the caveat is for a fault that the host can fake; a good verdict cannot
  be faked by a late tick.

## Code step (2026-12-07)

As the design, with these notes:

- H3 changed with task 0363 (as the design says): no mark, so L(RP) on every tick from 2 and
  u @16 (`views::h3_...`).
- The event field is `host_stalled = LiveVerdict::host_stall_caveat()` (not the raw mark), so a
  change to `AllOk` while the mark is set does not say "host stalled" (Q3). ts-rs: optional
  (`host_stalled?: boolean`, `ts(as = "Option<bool>")`).
- `LiveVerdict::new(verdict, one_path)` (no mark) replaces the struct literals. Three test files
  outside the stack file list got only this change and one table row each:
  `lw-router/src/advice/tests.rs`, `lw-web/src/api/tests/report.rs`,
  `lw-support-report/src/i18n/catalog_tests.rs` (constructor only).
- `LiveVerdict::failing` is the one "failing verdict" rule; `OverrunHold` and `OutageAlert` use it.
- Topology (`topology.ts`): the router is not red from a `router_problem` in the stall view.
- The UI maps the `layer` arg of `vc.live_host_stalled` and the `verdict` arg of the advice to the
  verdict label.

## How to check

`ak ci remote`, then the UI build from the repo root.
