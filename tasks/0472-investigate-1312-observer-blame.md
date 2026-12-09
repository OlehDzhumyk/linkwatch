---
id: 0472
title: Investigate the lab 13:12 outage blamed on the observer (owner 2026-12-09)
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Owner questionnaire 2026-12-09: on the lab, the 13:12 Wi-Fi outage (session 20261208T112858Z) was blamed on the observer, at -61 dBm and 60% busy channel. Owner choice: investigate with the recorded data. Change a rule before 1.0 only if a defect is proven (analyzer frozen).

## Done when

- [ ] Read-only investigation (Opus): which signals made the observer attribution; whether they were true host faults or Wi-Fi/radio effects; quote only aggregates (no raw lines, no SSID, no LAN address).
- [ ] Verdict: defect proven (with the failing input and the rule file:line) or attribution correct.
- [ ] If a defect: a fix task with a red test spec; else a note in this file.
- [ ] Owned files: tasks/0472-investigate-1312-observer-blame.md

## How to check

The result is written in this file; no code change in this task.


## Result (Opus investigation, 2026-12-09, partial)

- Verdict: attribution probably correct; no defect proven. Session files were not read (they need sudo).
- Host evidence (system journal, aggregates): at about 13:12:28 UTC a remote developer-tool runtime (about 475 MB unpacked) was copied in over SSH and unpacked. The SSH source was a link-local address on the measured Wi-Fi interface. The Ethernet path carried no SSH traffic. No kernel driver, USB or Wi-Fi disconnect lines.
- Rule trace (master a2a50eb5): observer origin only from `attribution.is_observer()` (`analyze/stages/facts.rs:65`); `grade.rs:48-49` with one host suspect over `OBSERVER_RATIO`; likely suspects SelfTraffic (`candidates.rs:56-62`) or Overrun (`candidates.rs:64-74`); nothing in `network.rs:29-46` contradicts it.
- The radio values (-61 dBm, 60 % busy) are below `WEAK_SIGNAL_DBM` (-75) and `BUSY_CONGESTED_PCT` (70) and are not inputs of the observer rule (ADR 0010 §10).
- Open: which suspect fired and the outage length (if over about 37 s, self-traffic alone cannot cover it). Needs one read of the 13:05-13:20 window (sudo).
- Follow-up: run developer-tool installs and updates on the lab over the Ethernet address, or between sessions.
