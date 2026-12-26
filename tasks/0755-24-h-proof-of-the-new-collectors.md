---
id: 0755
title: "One recording of 7 days proves the new collectors"
status: blocked
priority: p2
size: s
depends: 0667, 0670, 0671, 0672, 0674, 0643, 0651, 0668, 0669, 0673, 0682, 0684, 0686, 0688, 0760, 0762, 0763, 0841, 0844, 0847, 0861, 0862, 0863, 0864, 0692, 0852, 0857
branch:
---

## Why

Replaces the last boxes of tasks 0230 and 0231 (owner 2026-12-23). One recording for all collectors, not one for each task.
The owner accepted one recording of 7 days on the lab host after the last Linux collector (2026-12-23). It also serves 0672 and 0644. Blocked until then; the owner names the day. It is a CI host now (HANDOFF section 2).

Correction, 2026-12-26 (backlog check; it wins over the text of this file): 0692, 0852 and 0857 are in `depends`: their proof uses the same recording, or must come before it.

## Done when

- [ ] One real session of 7 days on the lab host has each new event of the collectors in `depends`, or its `reader_state`.
- [ ] The report gives counts, bytes per day and the time of each read. It has no raw line and no address.
- [ ] A follow-up task names the first reader of the data: the scenarios in `tasks/0230-*.md` and `tasks/0231-*.md` (section 3 of each).
- [ ] The HTTP probe (0675) is off by default, so this proof does not need it.
- [ ] One table adds up all collectors together: CPU time and MB per day.
- [ ] The table names the first reader of each new event. An event with no reader after the analysis is a candidate to remove.
- [ ] Proof on a real host, moved here from the code tasks (2026-12-25), so that a code task closes at its merge. Each line has a result or "not checked":
- [ ] 0682, 0684, 0686, 0688: each new reader ran inside the systemd unit, or gave `reader_state` with the reason.
- [ ] 0684: the time of each new read and the bytes of one real hour on a host with `cpufreq`, `cpuidle` and a real adapter (measured only for 10 minutes in a container).
- [ ] 0668: an ICMP error on a ping socket, a sleep and a full load give the stored values that the tests expect.
- [ ] 0692: one read of the neighbour table: the states and the time of the read, without addresses.
- [ ] 0841: a real reload of the driver on Wi-Fi shows the values of the ticks around it.
- [ ] 0847: a station and survey answer of a real driver is a test input (no BSSID, no MAC); bytes per day of the station record; the class counts at the start of an association against `MIN_FRAMES_TO_JUDGE_CLASSES`.
- [ ] 0852: the bytes of one hour, the time of `GetFirewallStatus` and of a real rule list, one run inside the systemd unit.
- [ ] (owner 2026-12-26, [docs/design/analysis-concept.md](../docs/design/analysis-concept.md) section 7, P7): each new event of the recording has its row in the catalogue of 0864. A stored field with no row fails the test of 0864.

## How to check

The report; `linkwatch analyze` on the session gives no new blame.

Files you own: `tasks/0755-*.md`, the follow-up task file
