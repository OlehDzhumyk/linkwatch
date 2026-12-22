---
id: 0551
title: Guest route rows check the status code; alias walk costs less; two deletions
status: dropped
priority: p3
size: s
depends: 0547
branch:
---

## Why

Review 0547 r1 (`reviews/2026-12-21-0547-claude-opus-5-5-r1.md`). No leak today. Test strength and observer cost.

## Done when

- [ ] The `Call::Page` rows of `crates/lw-web/src/api/tests/guest_routes.rs` assert the status code. The module doc is current.
- [ ] `alias_names` in `crates/lw-model/src/iface_alias.rs` rebuilds an object only when a key changes.
- [ ] `rekey` lives in `lw-model` next to `alias_names`; `guest_view.rs` calls it.
- [ ] A row in the `lw-store` redact test: a non-`iface` string and a key clash (`crates/lw-store/src/evidence/redact_tests.rs`).
- [ ] The alias step of guest `evidence_for` is deleted if a test shows `json_for` gives the same result. The re-export `alias_names` in `guest_view.rs` is deleted.
- [ ] Owned files: `crates/lw-web/src/api/tests/guest_routes.rs`, `crates/lw-web/src/api/tests/guest_view.rs`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-model/src/iface_alias.rs`, `crates/lw-store/src/evidence/redact_tests.rs`, `CHANGELOG.md`

## How to check

Full CI on the CI host. No golden change.

## Dropped

Merged into 0488 (triage 0595, 2026-12-22). All boxes are still open on b841f044.
