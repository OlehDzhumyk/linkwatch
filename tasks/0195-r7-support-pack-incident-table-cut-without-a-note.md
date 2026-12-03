---
id: 0195
title: R7: the support pack incident table drops the oldest incidents without a note
status: done
priority: p2
size: s
depends: 
branch: t3/6a9e6687
---

## Why

Live-data test of master (cd54699). The pack of a 5-day session says "73 incident(s)" and
the table has 50 rows (`MAX_ROWS` in `support_report/incident_rows.rs`, newest first). No line
says that 23 rows are missing. The newest rows are 1 s micro-drops. The 4 outages of the first
day (3-4 s each, the longest of that day) are not in the table, and a reader of the ISP pack
cannot know. Task 0162 fixed the ask times only; the table itself stays silent.

The same cut is in the `text`, `md`, `html` and `json` formats (`incidents` has 50 entries and no
count of the rest).

Failing input (synthetic): 60 episodes of one path, 55 of 1 s and 5 of 4 s, the 5 long ones the
oldest. Expected: the table says "50 of 60 shown" (EN and UK), and the longest outages are in
the table. Today: 50 rows, no note, the 5 long outages missing.

Model: Sonnet. Kind: behaviour change; JSON gains a field (needs the owner's yes for a stored
format: the pack JSON is an output, not a stored file; say so in the PR text).

## Done when

- [x] Every format says how many incidents exist and how many rows show (EN and UK strings).
- [x] The table keeps the longest outages even when they are old (rule written in a doc line: for example all outages, then the newest micro-drops up to `MAX_ROWS`).
- [x] Test with the failing input; fails on the old code. Golden diff explained per entry.

## How to check

`TARGET_VOLUME=lw-target-0195 scripts/ci.sh --docker` passes.
