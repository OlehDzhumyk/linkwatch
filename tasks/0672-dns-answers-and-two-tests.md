---
id: 0672
title: "DNS answers: what an answer held, invented addresses, interception"
status: todo
priority: p2
size: m
depends: 0667, 0760
branch:
---

## Why

A provider can invent an address for a name that does not exist, or answer in place of another DNS server. No session shows it.
Specification: [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md), rows C1 to C4, section 3.4, decision D2.

## Done when

- [ ] Event `dns_answer` with the fields and the bound of section 3.4. The addresses are only in the salted hash.
- [ ] Event `dns_test` for the tests `reserved_name` and `no_server`. The answer classes are those of section 3.4.
- [ ] The tests run only as decision D2 says (owner 2026-12-22: both on by default, after one day of test N on the lab host). `[dns_tests] enabled = false` stops both and gives `reader_state` `off`. The key is not in `[targets]`.
- [ ] No tick waits for a test. Both tests wait as the lock of 0760 says.
- [ ] A test that could not be sent gives `not_sent`, never `no_answer`.
- [ ] Test `no_server` is off by default when this task is merged. It is on by default only after one day on the lab host (the recording of 0755). The report has the result; the lab data stay out of the repository.
- [ ] Parser tests: a cut packet, a loop in the name, 0 and 200 records, a foreign answer.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`; the row of this task in section 5 of the specification is the start.
- [ ] A guest sees no new address, name or raw total (test).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated.

Files you own: new `crates/lw-sense/src/probe/{dns_facts,dns_tests}.rs`, `crates/lw-sense/src/probe/dns.rs`, new `crates/lw-run/src/dns_tests_task.rs`, `crates/lw-run/src/tick.rs` (only the call), `crates/lw-run/src/lib.rs`, new `crates/lw-model/src/model/dns_facts.rs`, `crates/lw-config/src/**`, `testdata/compat/config-keys.txt`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0672-*.md`
