---
id: 0547
title: Guest follow-ups from review 0545: one alias walker, UI test for the hidden label, guest flag, root routes in the table test
status: todo
priority: p2
size: s
depends: 0545
branch:
---

## Why

Review 0545 r1 (`reviews/2026-12-20-0545-claude-opus-5-5-r1.md`). No leak today. Rule drift and test gaps.

## Done when

- [ ] One `alias_names` over a JSON value lives in `lw-model` (`crates/lw-model/src/iface_alias.rs`). `lw-web` guest view and `lw-support-report` evidence call it (`crates/lw-web/src/api/guest_view.rs:322`, `crates/lw-support-report/src/evidence.rs:167`). The `lw-store` walk (`crates/lw-store/src/evidence/redact.rs:337`) uses it too if it fits. No golden change.
- [ ] A UI test covers the "hidden" label: a card and a link event, EN and UK, and the owner copy keeps its address (`src/web/ui/test/guest_rows.mjs`).
- [ ] The API has a guest flag; the UI reads it, not the value `0.0.0.0`. The gateway in `wifi.ts:197` and `topology.ts:225` shows "hidden" to a guest.
- [ ] The route table test starts at `crates/lw-web/src/lib.rs` and lists the routes outside `/api` (`crates/lw-web/src/api/tests/guest_routes.rs:115`).
- [ ] A hex and colon run of more than 8 groups does not leave a following address visible (`crates/lw-model/src/redact_ip.rs:109`). A table row.
- [ ] Owned files: `crates/lw-model/src/iface_alias.rs`, `crates/lw-model/src/redact_ip.rs`, `crates/lw-model/src/redact_tests.rs`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/tests/guest_routes.rs`, `crates/lw-support-report/src/evidence.rs`, `crates/lw-store/src/evidence/redact.rs`, `src/web/ui/src/format.ts`, `src/web/ui/src/wifi.ts`, `src/web/ui/src/topology.ts`, `src/web/ui/test/guest_rows.mjs`, `src/web/ui/dist/**`, `CHANGELOG.md`

## How to check

Full CI on the CI host. UI: `npm ci --ignore-scripts && npm run check && npm run build`.
