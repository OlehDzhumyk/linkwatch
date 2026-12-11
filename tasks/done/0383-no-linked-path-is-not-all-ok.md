---
id: 0383
title: "A session where no path ever had link does not get the all_ok_clean headline"
status: done
priority: p1
size: s
depends:
branch: t3/w11-live-on-base
---

## Why

Found by the 0278 worker (2026-12-08) while it built `verify-linkwatch`. Input: a session where
no interface has link for the whole run (`wlan0` and `eth0` both `link_down`). The live verdict is
`unknown`, but the report headline is "All monitored paths are healthy with no drops recorded."
(`all_ok_clean`). Cause: `single()` returns `None` and the headline falls through to the last
branch of `crates/lw-core/src/verdict/mod.rs` (about :340). The headline must never say healthy
when nothing was measured. Release blocker (live and report disagree).

## Hard cases

| Case | Report headline | Live headline | Test |
|---|---|---|---|
| All paths `link_down` all run | `nothing_measured`, verdict `unknown` | same (live `unknown` is no live verdict) | `verdict::tests::nothing_measured` row "both" |
| One path `link_down` all run, one ok | `all_ok_clean` (unchanged) | same | `a_measured_path_or_a_live_failure_keeps_its_own_headline` |
| The only path `link_down` all run | `nothing_measured` (base: `single_clean`) | same | row "one" |
| Link, never an address, all run | `nothing_measured` | same | row "no address" |
| Link only in the first minute, then down | unchanged: the path was measured | unchanged | none; see Follow-ups |
| Live `unknown` with ticks but no link | `nothing_measured` | `nothing_measured` | rows with `live(Unknown)`, cached basis |
| Live verdict names a failure, nothing measured | report: `nothing_measured` | the live layer sentence (never hidden) | `..._keeps_its_own_headline` (`router`) |

Rule: every interface has `ticks == 0`, at least one has `no_link_ticks > 0`, and the report has
no episode (`verdict/nothing_measured.rs`). A live verdict that names a failure wins.

## Done when

- [x] Red first: a row (lowest layer, verdict headline tests) with every path `link_down` all run
      fails on base: it gets `all_ok_clean`.
- [x] The headline says no path had link (a new or existing code; EN and UK text; `Msg`), and
      live, report, Markdown and support pack agree (AGENTS.md "Hit every surface").
- [x] `verify-linkwatch` gets an expected row for this case, or the skill says why not.
- [x] Golden: no change, or each entry explained (behaviour change, ADR 0003).

## How to check

`ak check fast`; full CI; local golden check; `verify-linkwatch`.

## Follow-ups

- Link only in the first minute, then down for the rest of the run: the path counts as measured,
  so the headline can still say healthy over a run that measured one minute. A share-of-time rule
  (measured ticks against no-link ticks) needs a decision on its limit.
- `verify-linkwatch` has no `nothing_measured` row: a second daemon run needs a second config in
  `testdata/verify-linkwatch/` (not owned by this brief).
- Review 0379 r2 Opus f2 (should CONFIRMED, before this task): `crates/lw-run/src/summary.rs:79` gives a
  no-link session `availability_pct` 0.0 (`unwrap_or(0.0)`); the Sessions list shows a red "0.00%" pill
  beside the `unknown` verdict. Write no availability (null) when no path had a measured tick.
- Split from stack w11-live (coordinator, 2026-12-08): 0379 failed round 2, so 0383 merges alone on
  branch t3/w11-0383 (commits cherry-picked from t3/w11-live-on-base f40c3b5, 97fc08d, d228fa6, 00c186b).
- Review 0383 r1 Opus f1 (should): the summary test helper `record()` (`crates/lw-run/src/summary/tests.rs:92`)
  calls `classify::verdict` without the `takes_part_in_verdict` filter that production uses
  (`tick.rs:44`), so row "a Wi-Fi without link fails" expects `single_path` where production gives `unknown`.
- Review 0383 r1 Opus f2 (nit): in the first seconds of a live session (DHCP pending, no measured tick)
  the headline says "No path was measured ... during this session." instead of a waiting text.
- Architecture review 12 f7 (nit, accepted): the advisor gives no step for `nothing_measured`
  (`lw-router` is frozen). f4: the share-of-time limit above needs an owner decision.
