---
id: 0863
title: "The router and the access point have a key that stays the same after a restart"
status: todo
priority: p1
size: s
depends: 0868
branch:
---

## Why

Owner 2026-12-26 ([docs/design/analysis-concept.md](../docs/design/analysis-concept.md), P6). `RtnlEvent.gateway_mac_hash` uses a random key for each run of its listener. "Usual here" belongs to one network and one access point, so a level cannot continue after a restart. 0704 and 0761 can use the key.

## Done when

- [ ] First check if a stable key already exists in the stored data. If it does, close this task with the place.
- [ ] A hash with the salt of the data folder, as `PublicAddrEvent.hash` has. The same device gives the same key after a restart (test). Another data folder gives another key (test).
- [ ] No MAC and no network name is stored or printed. A platform that hides them gives "not known", never a key of a placeholder.
- [ ] The support pack and the guest do not get the key (test). The brief needs a privacy review.
- [ ] Collect only: no rule reads the key.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: `crates/lw-sense/src/rtnl_events/**`, `crates/lw-model/src/model/rtnl_event.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view/**`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `tasks/0863-*.md`
