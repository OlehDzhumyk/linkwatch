---
id: 0677
title: "Linux: the small values that lan-and-web-collection.md put to 'later'"
status: doing
priority: p1
size: s
depends: 0667
branch: t3/task-0677
---

## Why

Owner 2026-12-22: "треба збирати всі дані які можем на кожній платформі". The proposal "later" of these rows changes to "now". None needs a new permission.

## Done when

- [ ] Rows F3 (`time_squeeze`), F4 (IPv6 error counters), F5 (PSI `full`), D7 (codes and roam time of wpa_supplicant).
- [ ] Each value is optional: "not read" is different from 0. Collect only: no finding, no golden change.
- [ ] Guests and the support pack get no address.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-sense/src/run_counters.rs`, `crates/lw-sense/src/run_counters/host.rs`, `crates/lw-sense/src/run_counters/psi.rs`, `crates/lw-sense/src/run_counters/tests.rs`, `crates/lw-sense/src/managers/mod.rs`, `crates/lw-sense/src/managers/parse.rs`, `crates/lw-sense/src/managers/parse_tests.rs`, `crates/lw-run/src/managers_task.rs`, `crates/lw-run/src/managers_task_tests.rs`, `crates/lw-model/src/model/run_counters.rs`, `crates/lw-model/src/manager_event.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (exports only), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-store/src/evidence/redact_tests.rs`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `crates/lw-store/src/compat_tests.rs`, `testdata/compat/session-fields.txt`, `testdata/compat/api-fields.txt`, `src/web/ui/src/api/**` (generated), `src/web/ui/dist/**` (generated), `docs/CONTRACTS.md`, `docs/design/lan-and-web-collection.md`, `CHANGELOG.md`, `tasks/0677-*.md`
