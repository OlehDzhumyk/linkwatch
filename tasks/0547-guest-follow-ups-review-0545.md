---
id: 0547
title: Guest follow-ups from review 0545: one alias walker, UI test for the hidden label, guest flag, root routes in the table test
status: done
priority: p2
size: s
depends: 0545
branch: t3/task-0547
---

## Why

Review 0545 r1 (`reviews/2026-12-20-0545-claude-opus-5-5-r1.md`). No leak today. Rule drift and test gaps.

## Done when

- [x] One `alias_names` over a JSON value lives in `lw-model` (`crates/lw-model/src/iface_alias.rs`). `lw-web` guest view and `lw-support-report` evidence call it (`crates/lw-web/src/api/guest_view.rs:322`, `crates/lw-support-report/src/evidence.rs:167`). The `lw-store` walk (`crates/lw-store/src/evidence/redact.rs:337`) uses it too if it fits. No golden change.
  Evidence: 831105fb; `iface_alias::tests::a_json_value_names_each_mac_form_name_by_its_alias`; `grep -rn "fn alias_names\|fn alias_ifaces" crates` gives one line. The `lw-store` walk uses it (key clash there was last-wins; now first-wins).
- [x] A UI test covers the "hidden" label: a card and a link event, EN and UK, and the owner copy keeps its address (`src/web/ui/test/guest_rows.mjs`).
  Evidence: b32e711f; `npm run check` fails with 4 errors when `linkAddress` is `ipv4 + "/" + prefix`, 4 when the link event loses `ev.addr_hidden`.
- [x] The API has a guest flag; the UI reads it, not the value `0.0.0.0`. The gateway in `wifi.ts:197` and `topology.ts:225` shows "hidden" to a guest.
      Done in 0550.
  NOT DONE: `StatusResponse` is in `crates/lw-web/src/api/live.rs`, and the UI state is in `src/web/ui/src/state.ts`; neither is an owned file.
- [x] The route table test starts at `crates/lw-web/src/lib.rs` and lists the routes outside `/api` (`crates/lw-web/src/api/tests/guest_routes.rs:115`).
  Evidence: 8d0b7342; `every_route_of_the_table_is_listed` with 10 root rows (`Call::Page`).
- [x] A hex and colon run of more than 8 groups does not leave a following address visible (`crates/lw-model/src/redact_ip.rs:109`). A table row.
  Evidence: c5465acb; 4 rows in `IPV6` of `redact_tests.rs`; on the base the guest read `[hidden]:2001:db8:a:b:c:d:e:f` and `[hidden]:fd12:3456::1`.
- [x] Owned files: `crates/lw-model/src/iface_alias.rs`, `crates/lw-model/src/redact_ip.rs`, `crates/lw-model/src/redact_tests.rs`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/tests/guest_routes.rs`, `crates/lw-support-report/src/evidence.rs`, `crates/lw-store/src/evidence/redact.rs`, `src/web/ui/src/format.ts`, `src/web/ui/src/wifi.ts`, `src/web/ui/src/topology.ts`, `src/web/ui/test/guest_rows.mjs`, `src/web/ui/dist/**`, `CHANGELOG.md`
      Closed 2026-12-21.

## How to check

Full CI on the CI host. UI: `npm ci --ignore-scripts && npm run check && npm run build`.
