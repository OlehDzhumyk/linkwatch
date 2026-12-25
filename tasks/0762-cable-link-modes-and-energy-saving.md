---
id: 0762
title: "Cable: link modes and energy saving, raw values (step E3 of 0221)"
status: todo
priority: p1
size: m
depends: 0667
branch:
---

## Why

Source: [docs/design/feature-map.md](../docs/design/feature-map.md), K19. Step E3 of the accepted [docs/design/ethernet-telemetry.md](../docs/design/ethernet-telemetry.md). It was a part of 0221, which waits for a really bad cable. The collection does not wait.

## Done when

- [ ] One generic netlink socket type serves nl80211 and ethtool. The nl80211 tests still pass.
- [ ] `common_max_mbps` and `eee_active` are stored with the names and the place of the specification. Raw values only.
- [ ] A card that does not answer gives "missing"; a reader that cannot read gives `reader_state` of 0667. Never 0.
- [ ] Parser tests with made-up bytes: a cut message, an unknown attribute, no partner values.
- [ ] Collect only: no finding, no verdict. No golden file changes. A guest sees no new address, name or raw total (test).
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI work.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". Bindings are generated.

Files you own: `crates/lw-sense/src/genl/**`, `crates/lw-sense/src/wifi/netlink.rs`, new `crates/lw-sense/src/ethtool/**`, `crates/lw-sense/src/lib.rs`, `crates/lw-sense/src/run_counters/link.rs`, `crates/lw-model/src/model/run_counters.rs`, `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**`, `CHANGELOG.md`, `tasks/0762-*.md`
