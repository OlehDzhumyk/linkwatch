---
id: 0625
title: "analysis: name and limit what still grows in a session without retention"
status: todo
priority: p3
size: m
depends: 0615
branch:
---

## Why

After 0238 and 0615 a whole session without retention still grows by about 1.4 MB per day (measured,
docs/ROADMAP.md §9). The known lists (one Wi-Fi path, minute medians of two paths) are about 1.0 MB per
day (calculated). The rest is not explained. With retention (7-day window) nothing grows.

## Done when

- [ ] A measurement names what holds the unexplained part, or shows that it is noise (more than one run).
- [ ] The Wi-Fi readings have a bound, or the task says why not: they are read as a median around each episode, so a bound must not change what an episode shows.
- [ ] `docs/ROADMAP.md` §9 names this task in place of "No task owns this rest yet", and has the new numbers.

## How to check

The 60-day memory test of task 0238; the checks of AGENTS.md "Verifying"; no golden diff.
