---
id: 0390
title: A session that measured almost nothing is not called healthy (share-of-time limit)
status: blocked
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
- [ ] Every surface of `nothing_measured` gets the new code: Markdown, JSON, support pack EN/UK, web UI
      EN/UK, Sessions list.

## How to check

`ak check fast`; full CI; local golden check (no golden change expected: name any).

## Follow-ups

- Blocks the last box: the Sessions list reads `summary.json`, not the report headline.
  `crates/lw-run/src/summary.rs` (`Summary::json`) writes `all_ok` when any tick was healthy, so a
  1 min of 20 h run still shows "All OK" there. The file was not in the brief. Fix: count the
  no-link ticks in `PathTicks`, and write `unknown` under the share of `verdict::limits` when no
  failing verdict was seen (make the rule of `verdict/nothing_measured.rs` public; do not copy it).
- The Now card shows the report headline only when the live verdict is the same (`now.ts`, `agrees`).
  With the link back, the card shows the live healthy sentence; the report tab says "little measured".
