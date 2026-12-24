---
id: 0825
title: "The scan listener works again after a reload of the Wi-Fi driver"
status: todo
priority: p2
size: s
depends: 0649
branch:
---

## Why

Round 1 of the review of 0649 (`reviews/2026-12-24-0649-*`, f7). When the module cfg80211 is loaded again, the kernel removes the group membership of each open netlink socket and sets no socket error. The scan listener (`scan_listen.rs`) then gets no more scan events, and the session does not say it. The defect is older than 0649. Found by reading the kernel source, not on a real host.

## Done when

- [ ] A red test first: a known path gets a new interface index on a silent source. The listener must open its group again. If the test is green on the base, write why here and close the task.
- [ ] It uses the same rule as the listener of 0649. There is no second copy of that rule.
- [ ] The time between is a stored gap, and the reader state is never "on" when the open fails.
- [ ] A search for each other long-lived netlink socket of the program: one row each in this file, with "repaired" or why it is correct.
- [ ] First step, review 0649 round 3, f1: a test that is red when the names are read only for an unknown index. In `a_message_goes_to_the_name_that_has_the_index_now`, send the unknown index 77 before `index.set`, not after it. Then f2: the module head says "only when the state changed between" and "the `gap` (and a `task_restart`, when the open failed)".
- [ ] Review 0649 round 2, f3: a flow of messages with no pause of 500 ms delays the look of the notice listener without end. The states of the paths still come, and the look reads the index at most one time in its period. This limit is not for the read at a message: that read stays.

## How to check

The tests, each red without the change; full CI on the CI host. No golden file changes.

Files you own: `crates/lw-sense/src/wifi/**`, `crates/lw-run/src/wifi_tasks.rs`, `crates/lw-run/src/wifi_tasks/**`, `CHANGELOG.md`, `tasks/0825-*.md`
