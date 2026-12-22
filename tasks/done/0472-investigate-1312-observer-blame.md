---
id: 0472
title: Investigate the lab 13:12 outage blamed on the observer (owner 2026-12-09)
status: done
priority: p1
size: s
depends:
branch:
---

## Why

Owner questionnaire 2026-12-09: on the lab, the 13:12 Wi-Fi outage (session 20261208T112858Z) was blamed on the observer, at -61 dBm and 60% busy channel. Owner choice: investigate with the recorded data. Change a rule before 1.0 only if a defect is proven (analyzer frozen).

## Done when

- [x] Read-only investigation (Opus): which signals made the observer attribution; whether they were true host faults or Wi-Fi/radio effects; quote only aggregates (no raw lines, no SSID, no LAN address).
- [x] Verdict: defect proven (with the failing input and the rule file:line) or attribution correct.
- [x] If a defect: a fix task with a red test spec; else a note in this file.
- [x] Owned files: tasks/done/0472-investigate-1312-observer-blame.md

## How to check

The result is written in this file; no code change in this task.


## Result (Opus investigation, final 2026-12-13)

- Verdict: **attribution correct; no defect.** Status done; no fix task.
- Date: the outage was on **2026-12-08**, 13:12:19.4-13:12:22.4 UTC (3.0 s, 3 bad Wi-Fi ticks: 1 `wan_down`, 2 `lan_down`). The 2026-12-09 13:05-13:20 window holds 901 ok ticks per path and no outage.
- Report (daily/20261208.json, generator 0.13.0): kind `observer`, verdict `single_path`, `observer_confirmed`, confidence medium, Wi-Fi only.
- Suspect: **SelfTraffic**. All 3 bad ticks are heavy (`is_heavy`, `crates/lw-core/src/analyze/ingest/record.rs:100-105`): 3.3-6.3 MB per tick (26-50 Mbit/s >= 10 Mbit/s) and 3294-5782 packets per tick (>= 2000/s).
  Candidate `candidates.rs:57-64`: 3 x 1 s + 5 s = 8 s, clamped to 3 s (`candidates.rs:29-31`); covers 100 % >= `OBSERVER_RATIO` (`grade.rs:61-63`); Strong -> `ObserverConfirmed` (`grade.rs:48-49`).
  No other suspect: tick interval max 1.001 s (no Overrun), no speed test, power save off, no host alerts.
- Own traffic (Wi-Fi samples 13:12:08-13:12:25, 18 ticks): 192 MB in, mean 85 Mbit/s, packets per tick median 7663, max 22736.
  Gateway RTT median 49 ms, max 474 ms, before the loss; it went back to about 5 ms at 13:12:26, when the traffic stopped.
  This matches the partial result: an SSH copy of a developer tool over the Wi-Fi link (journal about 13:12:28).
- Host signals 13:05-13:20 (90 `host` records): cpu % median 0.12, max 21.4; load1 median 0.01, max 0.34; memory used median 6.1 %, max 7.7 %; temp 59-61 C; clock synced 90/90. No `counters` record in the window. Events: 90 heartbeats only.
- Radio 13:05-13:20 (90 records each): signal median -58 dBm (min -65); beacon loss 0; connected 90/90.
  Channel busy median 1.0 %, max 60.0 %. The max is the record at 13:12:21, inside the own transfer (rx 24.9 %). The -61 dBm / 60 % busy that the owner saw was the transfer itself, not a radio fault.
- No counter-evidence (`attribution/network.rs`): Ethernet had no link until 15:32 (no cross-path), no AP disconnect, no channel change.
- Follow-up (unchanged): run developer-tool installs and updates on the lab over Ethernet, or between sessions.
