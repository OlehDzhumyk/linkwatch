---
id: 0716
title: "One device: two trials by hand, the numbers decide"
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

With one device nobody counts what the router received. Two ideas can give a part of the answer. Nobody knows if real adapters permit them.
The owner accepted [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) (2026-12-22). Blocked: the pause, and the owner must be present.
Specification: section 8 of that document.

## Done when

- [ ] The owner is present and agreed to each run of one minute. The programs are small, outside the product, and are not committed.
- [ ] Trial A: a host with a cable and Wi-Fi sends frames from one adapter to the other through the router, with a packet socket. Written down: arrived or not, loss, one-way delay in both directions, adapters by driver name only.
- [ ] Proof that the frames used the air: the byte counters of **both** adapters grow by the sent bytes. Frames that the kernel returned inside the host do not count.
- [ ] Trial B: UDP to the router for 60 s. Written down: own retries and failed frames before and in the run, sent bytes, what the router answered, and if its web page still answers.
- [ ] No setting of the host stays changed (`sysctl`, routes, rules before and after are equal).
- [ ] The result is in section 8 of the spec with one of two words for each trial: "spec" or "dropped".
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

The numbers in the spec. A person repeats trial A one time.

Files you own: `docs/design/load-and-pair-tests.md`, `tasks/0716-*.md`

## Dropped

Owner yes, 2026-12-23 (docs/design/feature-map.md, section 4). No task waits for it.
