---
id: 0823
title: "A restart or a session split does not forget a host alert of the last seconds"
status: todo
priority: p3
size: s
depends: 0753
branch:
---

## Why

Round 1 of the review of 0753 (`reviews/2026-12-24-0753-*`). The list of host alert times starts empty in a new session. A host alert some seconds before a restart or a split is then forgotten. If the readiness is `Go`, the canary mark can say healthy for an outage that starts right after it. The behaviour is older than 0753. Found by reading, not measured.

## Done when

- [ ] A red test first: a host alert, a session split, then an outage 5 s later. The mark must not say healthy. If the test is green on the base, write why here and close the task.
- [ ] After a split, the new session keeps the times of the last window of the mark. After a restart, the mark reads them from the stored session or says "unknown", never healthy.
- [ ] f1 to f3 of the review: the memory cost in `host_alerts.rs` and in the CHANGELOG is 24 KiB (or the list removes the oldest time before the push and 12 KiB is true); the comment on the covered time says "without clock steps"; the test comment in `canary_live_tests.rs` names a step that agrees with the time of the alert.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: `crates/lw-live/src/**`, `crates/lw-run/src/session_run.rs`, `crates/lw-run/src/tick/canary_live_tests.rs`, `crates/lw-run/src/tick/verdict_track.rs`, `CHANGELOG.md`, `tasks/0823-*.md`
