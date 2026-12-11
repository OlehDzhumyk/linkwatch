---
id: 0379
title: "The Now view lists an open incident only for a path in the verdict whose live verdict names a layer"
status: done
priority: p1
size: s
depends:
branch: t3/w15-0379
---

## Why

Quality review before v0.14.0 (2026-12-07, Opus, range f2d4921..10e6dbd), f1 must CONFIRMED (code
path) and f2 should PLAUSIBLE. `src/web/ui/src/now.ts` `openRuns` lists every path whose debounced
live state is bad as an open network incident and adds 1 to `now-inc-count`. Input: `eth0`
carrier=false all run (`link_down`, `note_link` keeps it out of the verdict), `wlo1` ok, verdict
`all_ok`, report 0 network incidents. Result: "eth0 Link down since ..., still open", count 1, while
the headline says all paths are fine. f2: a Wi-Fi USB reset or power-save `link_down` is counted
as a network incident until the report gives it `origin=observer`. Release blocker (live view and
report must agree).

## Done when

- [x] Red first: a row in `views.mjs` (check-ui) for the unplugged-cable input above fails on base.
- [x] A path is listed only when it takes part in the verdict and the live verdict names a layer.
      Preferred: the monitor sends a per-path open-episode flag, so the UI holds no rule. That is an
      API field addition (ts-rs): owner yes first (coordinator rule 1); without it, use only
      existing API fields and say which.
- [x] f2: open runs are not added to `now-inc-count`, or they show a neutral "being checked" tone.
- [x] Arch review 11 f2 (PLAUSIBLE): a run during our own speed test or scan (`speedtest_active`,
      `scan_active`) is not counted either; best: the server sends open runs with their origin.
- [x] EN and UK strings; UI build; dist committed.

## How to check

`npm run check && npm run build`; full CI.

## Follow-ups

- Power save does not change the origin of an open run: the analyzer lets power save explain only
  episodes of at most `POWER_SAVE_MAX_TICKS` (2) ticks, and a debounced run is longer, so the report
  counts such a run as network too (r1 must: power save must not hide a real Wi-Fi run). If the
  owner wants a power-save run neutral live, the analyzer rule must change first.
- The driver-reset window of the live origin (`tick/open_run.rs` `limits`: 30 s before, 5 s after
  the bad state) copies the analyzer value `DRIVER_RESET_MAX_OFFSET_S` (5 s, `pub(super)` in
  lw-core). One shared constant needs an lw-core edit (not in this brief).
- The UI asks `/api/status` again at most every 5 s while a path has an open run (`live.ts`
  `OPEN_RUN_POLL_MS`), because an origin change sends no event. A `open_run` change event would
  remove the poll.

## Rounds 1-2 (branch t3/w11-live-on-base 52f0a6d, held, not merged; coordinator 2026-12-08)

- r1 musts (fixed in r2): power save hid a real Wi-Fi run (Opus, neon); `covered` read the filtered
  list (neon). r2 must (Opus, `reviews/2026-12-08-0379-claude-opus-5-5-r2.md` f1): a report episode
  of our speed test or of the host covers the live run from an old report snapshot; the outage that
  goes on after it stays hidden (the UI fetches the report only on a state or verdict change, cache
  60 s). Two rounds used: Needs owner (HANDOFF N4).
- The UI rule copies server rules (in verdict, origin) and cannot see carrier history. Every round
  found a new input. Recommended: the server sends, per path, the open run with its origin
  (decision N3: an API field), and the UI shows it with no rule.
