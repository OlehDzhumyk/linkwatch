---
id: 0649
title: "Linux: read the kernel notices 'no beacon' and 'no acknowledgement' of the Wi-Fi link"
status: in-progress
priority: p1
size: m
depends: 0640, 0628, 0667
branch: t3/task-0649
---

## Why

The kernel sends these notices to a netlink group that linkwatch already joins. They show that the fault is between the adapter and the access point, not the line.
Owner 2026-12-22: get the maximum from each platform. Source: `docs/design/platform-maximum.md`, L1 of section 3, task 2 of section 10.

## Done when

- [ ] Both notices are stored as events; no address is stored.
- [ ] A driver that sent no event yet is "supported: not known", never "no loss".
- [ ] The session stores that the source is open, with `reader_state` of 0667 and no mark of its own. An old session reads as "not known", never as "no event".
- [ ] Collect only. A later reader takes both notices as symptoms, never as an act of the access point (task 0656). The reader is a step of task 0600 or a new task after data from two drivers (test LT1).
- [ ] Review 0667, f13 and f14: a truncated netlink reply is `unreadable`, not `no_answer`; the extra scan of `busy_channel.rs` notes its state, or the report says why not.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI work.

## How to check

The tests, each red without the change; full CI.
