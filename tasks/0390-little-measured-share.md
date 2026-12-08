---
id: 0390
title: A session that measured almost nothing is not called healthy (share-of-time limit)
status: done
priority: p2
size: s
depends:
branch: t3/w16-0390
---

## Why

Owner N6 (2026-12-08): set a limit. Arch review 12 f4 / 13 f7, task 0383 Follow-ups: link only in the
first minute, then no link for the rest of the run: the path counts as measured, and the headline can say
healthy over a run that measured one minute (`verdict/nothing_measured.rs:17` checks `ticks == 0`).

Kind: behaviour change (headline). Model: Sonnet.

## Done when

- [x] `verdict::limits::MIN_MEASURED_SHARE` (proposal 0.05, with its reason: under 5 % of the seen
      ticks a "healthy" sentence describes minutes, not the run; 1 min of a 20 h run is 0.08 %).
- [x] With no episode and measured ticks / (measured + no-link ticks) < the limit over all paths, the
      headline says "almost nothing was measured" (own message code, verdict `Unknown` as 0383), not healthy.
      A report with an episode, or a live verdict that names a failure, keeps its sentence.
- [x] Rows: the 0383 input (1 measured min, then no link) red on base; at the limit; above it.
- [x] Every surface of `nothing_measured` gets the new code: Markdown, JSON, support pack EN/UK, web UI
      EN/UK, Sessions list.

## How to check

`ak check fast`; full CI; local golden check (no golden change expected: name any).

## Follow-ups

- Review r1 f1 (should PLAUSIBLE, owner question): the share sums all report interfaces; many idle seen paths dilute it (eth0 100 % + 20 no-carrier paths -> 4.8 % -> little_measured). Choose: sum over paths, or best single path share.
- Review r1 f2 (should, accepted limit): the Sessions list has no episodes; optional "outage, layer unknown" when `PathTicks.bad` > 0 and no failing verdict.
- Review r1 f3 (nit): EN title "Little measured" -> "Too little measured".

- The Now card shows the report headline only when the live verdict is the same (`now.ts`, `agrees`).
  With the link back, the card shows the live healthy sentence; the report tab says "little measured".
- `summary.json` is written once, when a session closes: sessions closed before this task keep
  `all_ok` in the Sessions list.
- The list has no episodes: it takes "no failing verdict" where the report takes "no episode". A
  short drop that the debounce hides, in a run under the limit, gives `unknown` in the list while
  the report keeps the sentence of its episode.
