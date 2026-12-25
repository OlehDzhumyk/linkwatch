---
id: 0674
title: "Web signs without a new contact: captive portal, metered, stages of the speed test"
status: todo
priority: p1
size: m
depends: 0667
branch:
---

## Why

NetworkManager often knows that a captive portal blocks the web. The own speed test measures the DNS time, the connect time and the first byte, and drops them.
Specification: [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md), rows E1 to E5, section 4.2.

## Done when

- [ ] Event `web_state` with `check`, `v4`, `v6`, `metered` and `portal_option`, with the bound of section 4.2.
- [ ] With the check of NetworkManager off, `v4` and `v6` are absent and `check` is `off`. A test shows that the guess of NetworkManager is not stored.
- [ ] NetworkManager, networkd and no manager: one test for each. No manager gives `reader_state` `not_here`.
- [ ] The URL of the portal and the URL of the check are in no record, log line or bundle.
- [ ] `SpeedResult` has the optional fields of section 4.2, also for a failed test up to the stage that it reached.
- [ ] `crates/lw-speed/src/lib.rs` becomes smaller. linkwatch opens no new connection: a test with a fake server counts them.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`; the row of this task in section 5 of the specification is the start.
- [ ] V63: this host uses a proxy, yes or no; never the address (docs/design/collection-inventory.md).
- [ ] A guest sees no new address, name or raw total (test).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated.

Files you own: `crates/lw-sense/src/managers/**`, new `crates/lw-sense/src/portal_option.rs`, `crates/lw-run/src/managers_task.rs`, new `crates/lw-model/src/model/web_state.rs`, `crates/lw-model/src/model/speed.rs`, `crates/lw-speed/src/lib.rs`, new `crates/lw-speed/src/stages.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0674-*.md`
