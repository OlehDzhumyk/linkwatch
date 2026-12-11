# 0020. All whole-session web builds run on one long-lived thread

* Status: decided by the coordinator 2026-12-11 (owner may revert)
* Date: 2026-12-11 (task 0508)

## Context

1. The web builds whole-session analyses for the report, the report export, a comparison and a
   support pack. The build permit (`build_permit`, `crates/lw-web/src/api/mod.rs`) lets one run at
   a time. Before this ADR each build ran on a thread of the tokio blocking pool.
2. glibc gives each thread that allocates a malloc arena and keeps freed memory in it. Task 0244
   measured the service on a 5-day lab session: one build peaks at about 40 MB, but VmRSS grew to
   235 MB after 24 builds (one arena per pool thread that took a build). `MALLOC_ARENA_MAX=1`
   held it at 56 MB. The unit file has `MemoryMax=256M`: systemd would kill the measuring process.
3. The workspace forbids `unsafe` (`unsafe_code = "forbid"`), so `malloc_trim(0)` needs an
   exception or a new crate. `MALLOC_ARENA_MAX` in the unit file covers only systemd starts (not
   Docker, not a manual `linkwatch run`), and it also limits the arenas of the probes.

## Decision

Every job that holds the build permit (`blocking_build`) runs on one dedicated std thread
(`crates/lw-web/src/api/build_thread.rs`): a channel of boxed jobs, the result back on a oneshot.

1. One thread, so one arena for all builds. The permit and `BUILD_WAIT` stay as they were.
2. The job also holds one disk permit (`MAX_DISK_READS`), as before. Other history reads keep the
   blocking pool and run while a build runs.
3. The thread catches a panic of a job and takes the next job. The caller gets 500.
4. The permit moves into the job: a client that disconnects does not free it before the build ends.
5. The thread starts at the first build and lives as long as the process. It is not joined at
   shutdown: a build only reads session files, so the process may end during one.
6. The test `build_rss_after_24_whole_session_builds_stays_under_the_bound` (ignored, release, Linux)
   holds VmRSS after 24 builds of a synthetic 5-day session within `BUILD_RSS_BOUND_KB` (32 MB)
   and checks that it does not grow. Before: 48 to 89 MB; after: 17 to 22 MB (docs/ROADMAP.md §9).

## Consequences

* Good: pure Rust, no `unsafe`, the same on every start method and every libc.
* Good: the memory of the builds no longer grows with the number of threads that took a build.
* Bad / cost: one more thread for the life of the process (idle between builds). A build that runs
  forever blocks all later builds; the permit already had this effect.
* Bad / cost: a slow build does not get a second CPU core; builds were serial before as well.

## Alternatives considered

* `malloc_trim(0)` after each build: needs `unsafe` or a libc crate; glibc only.
* `MALLOC_ARENA_MAX=1` in the unit file: systemd only, and it also changes the probe threads.
* A blocking pool of one thread: tokio has one pool per runtime; a second runtime costs more than
  one thread.
