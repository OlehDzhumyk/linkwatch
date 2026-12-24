---
id: 0825
title: "The scan listener works again after a reload of the Wi-Fi driver"
status: done
priority: p2
size: s
depends: 0649
branch: t3/task-0825
---

## Why

Round 1 of the review of 0649 (`reviews/2026-12-24-0649-*`, f7). When the module cfg80211 is loaded again, the kernel removes the group membership of each open netlink socket and sets no socket error. The scan listener (`scan_listen.rs`) then gets no more scan events, and the session does not say it. The defect is older than 0649. Found by reading the kernel source, not on a real host.

## Done when

- [x] A red test first: a known path gets a new interface index on a silent source. The listener must open its group again. If the test is green on the base, write why here and close the task.
- [x] It uses the same rule as the listener of 0649. There is no second copy of that rule.
- [x] The time between is a stored gap, and the reader state is never "on" when the open fails.
- [x] A search for each other long-lived netlink socket of the program: one row each in this file, with "repaired" or why it is correct.
- [x] First step, review 0649 round 3, f1: a test that is red when the names are read only for an unknown index. In `a_message_goes_to_the_name_that_has_the_index_now`, send the unknown index 77 before `index.set`, not after it. Then f2: the module head says "only when the state changed between" and "the `gap` (and a `task_restart`, when the open failed)".
- [x] Review 0649 round 2, f3: a flow of messages with no pause of 500 ms delays the look of the notice listener without end. The states of the paths still come, and the look reads the index at most one time in its period. This limit is not for the read at a message: that read stays.

## The long-lived netlink sockets

By reading the kernel source of v5.7 and v6.12 (`genetlink.c`, `rtnetlink.c`, `kobject_uevent.c`). Not on a real host.

| Socket | After a reload of the driver or of cfg80211 |
| --- | --- |
| `wifi_events`, group `mlme` (`wifi/mlme.rs`) | repaired in 0649; the rule is now in `wifi_tasks/group.rs` |
| `scan_events`, group `scan` (`wifi/scan_listen.rs`) | repaired here, with the rule of `wifi_tasks/group.rs` |
| Requests of the `wifi` task: station, survey, extra scan (`wifi_blocking`) | repaired here: it is in no group, but it kept the old number of the nl80211 family, and each later read failed (`wifi/family.rs`) |
| Requests of the `wifi_scan` task (`wifi_scan_blocking`) | repaired here, same cause and same change |
| rtnetlink listener (`rtnl_events/socket.rs`, task `rtnl_task`) | correct: the kernel makes this family in built-in code, so no module removes its groups; its number is fixed |
| uevent listener (`sentinels/socket.rs`, task `sentinels_task`) | correct: same reason |

Each other netlink socket is open for one read only.

## How to check

The tests, each red without the change; full CI on the CI host. No golden file changes.

Files you own: `crates/lw-sense/src/wifi/**`, `crates/lw-run/src/wifi_tasks.rs`, `crates/lw-run/src/wifi_tasks/**`, `CHANGELOG.md`, `tasks/0825-*.md`
