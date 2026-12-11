---
id: 0399
title: A polluted observer can neither confirm nor deny a failure in compare (owner 2026-12-08)
status: done
priority: p2
size: s
depends: 0222
branch: t3/w18-0399
---

## Why

Review 0222 r1 f3; owner decision 2026-12-08: an observer with trust `not_confirmed` (polluted) can
neither confirm nor deny a failure of another point. Today it cannot confirm, but a polluted point that
stayed up still corrects a clean point's cause (`one_path::reconcile`, for example to "Wi-Fi problem at
this point"). M15 must work the same way in both directions.
Kind: behaviour change (compare). Model: Sonnet.

## Done when

- [x] `reconcile` (and any other compare rule) ignores a polluted session as a "stayed up" witness.
- [x] Row: a clean point fails, a polluted point stays up -> the clean point's cause is unchanged;
      red on base. Docs IA §10 M15 says both directions.
- [x] Every compare surface (JSON, Markdown, web, support pack) follows; no single-session change.

## How to check

`ak check fast`; full CI; UI check.

## Result

- When one clean point failed and only polluted points stayed up, there is nothing to compare: no
  concurrent incident is listed (the same as for a point with a gap).
- Compare JSON, Markdown, web and support pack read `unaffected` and `kind`, so no surface code changed.
- The cable of a polluted observer is no witness for another point; the own cable of one session still is.
