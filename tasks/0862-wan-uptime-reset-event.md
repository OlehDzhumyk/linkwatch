---
id: 0862
title: "The reset of the WAN uptime is a typed event, not a text"
status: todo
priority: p1
size: s
depends: 0868
branch:
---

## Why

Owner 2026-12-26 ([docs/design/analysis-concept.md](../docs/design/analysis-concept.md), P5). The reset of the WAN uptime of the router is evidence, but it is stored as the text of a `Note` (`crates/lw-run/src/observer.rs`). A change of the words loses the evidence. The hop change has the same fix in 0669.

## Done when

- [ ] A typed event with the uptime before and after. The note text stays for old readers.
- [ ] An old session with only the note gives the same report as before.
- [ ] A guest sees no new address, name or raw total (test). Collect only: no finding, no verdict, no web UI work.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: `crates/lw-run/src/observer.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view/**`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0862-*.md`
