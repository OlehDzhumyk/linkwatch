---
id: 0537
title: UI and release follow-ups of 1.1.0
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

Release reviews of v1.0.0..40f17ba1 (2026-12-16, Opus: quality and architecture) found no code must.

## Done when

- [ ] D-Bus match rules name their sender (`crates/lw-sense/src/managers/mod.rs`): a signal from another local user stores no event.
- [ ] `push_of` does not parse free note text (`crates/lw-run/src/host_push.rs`): one typed form, or one constructor and parser pair in lw-sense.
- [ ] The web UI has EN and UK text for the `manager` and `public_addr` events and for the new host alert kinds (`events.ts`, `format.ts`), or shows them as detail only.
- [ ] Push dedup `Told` is read when the session dir is set (`observer.rs`).
- [ ] Stats: a day without a summary just after UTC midnight is not `not_measured`.
- [ ] `manager` health: only a successful Ping reply counts as seen.
- [ ] `alert_test::scrub` does not replace every `/` when the URL path is `/`.
- [ ] Measure on lab: ticks per day with `scan_external`; if many, external scans are a Weak suspect (spec first).
- [ ] Subtraction: one finder for MAC-form names; `until_stop` next to `sleep_or_stop`; `Ctx::session_dir()`; `PathState::is_good`; `LinkState::is_up`; one `read_u64`; delete `ScanTracker::state`; delete `lw-sense/src/tunnel.rs`; `ManagerEvent::gap`; delete `set_mut` test shim.
- [ ] neon C f1 (CONFIRMED, for 1.1.1): `MAY_BE_ABSENT` in `crates/lw-run/src/session_choice.rs` lacks `/targets/stun` (equals `[]`): an upgrade from 1.0.0 with a default config splits the running session. A test: the 1.0.0 stored config and the 1.1.0 default config are `same_measurement`.
- [ ] neon C f2 (CONFIRMED): `compress_settled` in `crates/lw-store/src/writer/clock_step.rs:54` checks `is_step(l.day, today)` one way only: a future-day file closed plain by `end_clock_step` is never compressed during the run.
- [ ] neon C f3 (CONFIRMED): downgrade to 1.0.0 maps the 5 new `HostAlertKind` values to `Other`, which 1.0.0 counts as canary failure (`daily_canary.rs`, `evidence/marks.rs`). Add this to the downgrade note of the changelog.

- [ ] The open items of task 0538 (web UI follow-ups).

## How to check

Full CI on the CI host.
