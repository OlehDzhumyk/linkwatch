---
id: 0550
title: A guest flag in the status API; the UI hides the gateway for a guest
status: doing
priority: p2
size: s
depends: 0547
branch: t3/task-0550
---

## Why

Review 0545 r1 f3 and item 3 of task 0547 (not done: it needs files that 0547 did not own). The UI finds a guest by the value `0.0.0.0`. The gateway in `wifi.ts` and `topology.ts` still shows `0.0.0.0` to a guest.

## Done when

- [x] `StatusResponse` has a guest flag (`crates/lw-web/src/api/live.rs`). The owner view only gains a field. ts-rs bindings under `src/web/ui/src/api/` are regenerated and committed. Evidence: `guest` set by `guest_view::is_guest`; test `guest_flag_tests::the_status_flags_a_guest_and_not_the_owner` (inline in `live.rs`); `StatusResponse.ts` edited by hand to the ts-rs form (the Mac cannot run `cargo test`), CI checks the diff.
- [x] The UI reads the flag, not the value `0.0.0.0` (`src/web/ui/src/state.ts` and the file that reads the status, `format.ts`). Evidence: `state.isGuest()`; no `0.0.0.0` in `src/web/ui/src`; rows "an address that is not the marker" in `guest_rows.mjs`.
- [x] The gateway in `wifi.ts` and `topology.ts` shows "hidden" to a guest. The owner copy keeps its address. EN and UK rows in `src/web/ui/test/guest_rows.mjs`. Evidence: `format.gatewayText`; `GATEWAY_CASES` (guest, owner, old status without the flag, no gateway); `npm run check` passes.
- [x] Owned files: `crates/lw-web/src/api/live.rs`, `crates/lw-web/src/api/guest_view.rs`, `src/web/ui/src/state.ts`, `src/web/ui/src/format.ts`, `src/web/ui/src/wifi.ts`, `src/web/ui/src/topology.ts`, `src/web/ui/test/guest_rows.mjs`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `CHANGELOG.md`

## How to check

Full CI on the CI host. UI: `npm ci --ignore-scripts && npm run check && npm run build`.
