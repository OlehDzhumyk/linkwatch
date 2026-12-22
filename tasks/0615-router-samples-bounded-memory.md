---
id: 0615
title: The router samples of the analysis do not grow without a limit
status: doing
priority: p2
size: m
depends: 0238
branch: t3/task-0615
---

## Why

Task 0238 gave the RTT lists a limit. `router_samples` is now the largest list that grows: about 2 MB for each day with a poll of 15 s (calculated, not measured). A session without retention has no memory limit because of it.

## Done when

- [ ] The analysis keeps only the fields that its stages read, or a bounded form of them.
- [ ] No golden file changes, or each change is explained.
- [ ] A test fails when the list keeps whole records again.

## How to check

The 60-day memory test of task 0238 with router records; full CI.
