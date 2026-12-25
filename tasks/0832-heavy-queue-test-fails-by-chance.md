---
id: 0832
title: "The test of the heavy queue tells our own load from the load of the CI host"
status: in-progress
priority: p2
size: s
depends:
branch: t3/task-0832
---

## Why

The merge CI of 0828 was red on 2026-12-24 in `a_window_rebuild_on_the_heavy_queue_makes_no_host_late_tick` (`crates/lw-run/src/tests/heavy_queue.rs`): "a host-late tick ... while the queue worked". The same tree was green in the next run. The branch did not change `lw-run`. The cause is not proved. Possible: another program or test took the CPU of the CI host. In the red run the test took 72 s; the nextest config says 25 s on a fast host.

## Done when

- [ ] The cause is proved: a forced case gives the same text (for example, load beside the test), and the product rule is checked in the same case.
- [ ] The test still fails when the rebuild runs on the thread of the tick (mutation). It does not fail when only the host is busy.
- [ ] Not permitted: a retry, or a larger limit for "late", without the proof.
- [ ] If the rebuild does make a tick late on a slow host, that is a product defect: its own task.

## How to check

Repeat runs on a CI host with load and without load; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-run/src/tests/heavy_queue.rs`, `CHANGELOG.md`, `tasks/0832-*.md`
