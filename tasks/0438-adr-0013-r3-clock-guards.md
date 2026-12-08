---
id: 0438
title: ADR 0013 r3: wrong-forward NTP clock, a step while the service is down, crash order of the cap count
status: done
priority: p1
size: s
depends:
branch: t3/w27-0326
---

## Why

Third Opus report on branch t3/w27-0326 (2026-12-08, head 4f20805; ak keeps no round 3, so the findings are this task). Source: .git/handover/wave15/0326-opus-r3.md. Kind: design (ADR text and the 0326 plan). Done on branch t3/w27-0326 before its merge.

1. (should) ADR 0013:148. NTP synced but wrong forward: the 2-day cap only delays the loss; after 24 h in `stable` every unprotected real day goes and the warning disappears. Want: keep the cap while the clock's today is more than `AGE_DAYS_PER_DAY` after the newest pre-step day file; protect that day; show "clock moved N days ahead of the newest data at T"; test row.
2. (should) ADR 0013:146. A forward step while the service is down (same boot) is not seen. Want: write the (wall, BOOTTIME) pair each pass and at close; the first pass compares with it when `boot_id` is the same; test row.
3. (should) ADR 0013:154. Crash between unlink and state write loses the cap count. Want: reserve the cap count first, then unlink; test row.
4. (should) ADR 0013:332 and :238 still say window 7 days and "owner Q1"; the decision is 3 days below 384 MiB.
5. (nit) ADR 0013:161: say whether a hold continues across a new boot.

## Done when

- [x] Items 1-5 in the ADR and the 2a test table, on branch t3/w27-0326.

## How to check

`git show <head>:docs/adr/0013-continuous-mode-retention-and-daily-summaries.md | grep -n 'moved .* days ahead\|reserve'`; `ak tasks check`.
