---
id: 0832
title: "The test of the heavy queue tells our own load from the load of the CI host"
status: done
priority: p2
size: s
depends:
branch: t3/task-0832
---

## Why

The merge CI of 0828 was red on 2026-12-24 in `a_window_rebuild_on_the_heavy_queue_makes_no_host_late_tick` (`crates/lw-run/src/tests/heavy_queue.rs`): "a host-late tick ... while the queue worked". The same tree was green in the next run. The branch did not change `lw-run`. The cause is not proved. Possible: another program or test took the CPU of the CI host. In the red run the test took 72 s; the nextest config says 25 s on a fast host.

## Done when

- [x] The cause is proved: a forced case gives the same text (for example, load beside the test), and the product rule is checked in the same case.
- [x] The test still fails when the rebuild runs on the thread of the tick (mutation). It does not fail when only the host is busy.
- [x] Not permitted: a retry, or a larger limit for "late", without the proof.
- [x] If the rebuild does make a tick late on a slow host, that is a product defect: its own task.

## Result

- A stop of the whole process for 1.6 s (SIGSTOP) gives the red text: 10 of 10 runs of the old test. Load on the CPUs alone never did: 0 of 10 runs, and no late tick with 150 busy threads for each CPU.
- So the probable cause of 2026-12-24 is a stop of the CI host. One CI host is a virtual machine (WSL2). The log of the red run has no data about it: this is an inference, not a proof.
- The test has witness threads that only nap. A late tick is excused only when all of them were late at the same time after the tick was due, and only for that time. The limit for "late" is the same, and there is no retry.
- A run with an excused tick is green and prints "NOT PROVED: the host stopped". `success-output = "final"` in `.config/nextest.toml` shows it in CI.
- With load, a rebuild on the queue made no tick late. No product defect was found.
- Limit: the witnesses are threads of the test process. Our own fault that stops every thread of the process looks the same as a stop of the host.

## How to check

Repeat runs on a CI host with load and without load; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-run/src/tests/heavy_queue.rs`, `CHANGELOG.md`, `tasks/0832-*.md`
