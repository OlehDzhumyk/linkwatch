---
id: 0537
title: Release 1.1.0 review follow-ups: D-Bus sender, push note parsing, UI words for new kinds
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

## How to check

Full CI on the CI host.
