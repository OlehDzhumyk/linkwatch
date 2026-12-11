---
id: 0508
title: The service keeps about 235 MB after repeated web reports (malloc arenas), near MemoryMax 256M
status: done
priority: p1
size: m
depends:
branch: t3/task-0508-build-thread
---

## Why

Found by task 0244 (release candidate on the copied 5-day lab session, 2026-12-11; local Docker,
10 vCPU, release build of 90ba712b). One `linkwatch analyze` or `support-report` of the session
peaks at 39 to 41 MB. The service (`linkwatch run`) builds the same analyses for the web, one at
a time (`build_permit`), but on blocking threads. Measured VmRSS of the service:

| Requests (support pack JSON, 6 audience/language pairs per round) | default glibc | `MALLOC_ARENA_MAX=1` |
|---|---|---|
| 1 | 43 MB | 43 MB |
| 6 | 120 MB | 52 MB |
| 12 | 195 MB | 55 MB |
| 24, then 20 s idle | 235 MB (plateau) | 56 MB |

So the growth is memory that glibc keeps in one arena per thread after each build, not a leak and
not the report cache. The plateau follows the number of blocking threads that took a build. The
unit file has `MemoryMax=256M` (`deploy/linkwatch.service`): margin 8 % on this session; a host
with more cores, a longer session or two measured paths can pass it, and systemd then kills the
measuring process (an observer fault).

Synthetic reproduction (no private data): the multi-day session generator of the `sixty_day`
test in `lw-session` writes a 5-day session; in one process, run the web build path (report of a
session that is not running, then support packs) 24 times from the blocking pool and read VmRSS
from `/proc/self/status` after each. Expected: VmRSS stays below a named bound (for example
96 MB) and does not grow with the number of requests.

Fix ideas (pick one, with a reason, in an ADR if it changes the runtime): run all whole-session
builds on one dedicated thread; call `malloc_trim(0)` after each build; or limit the arenas at
start. No fix in task 0244.

## Done when

- [x] The reproduction above is a test (ignored by default if slow, as `sixty_day`) and fails on base.
- [x] After the fix the service RSS after 24 builds stays below the named bound; the numbers go into `docs/ROADMAP.md` section 9.

## How to check

`FULL=1 ak ci remote` GREEN; the ignored test run by hand in local Docker, numbers in the report.
