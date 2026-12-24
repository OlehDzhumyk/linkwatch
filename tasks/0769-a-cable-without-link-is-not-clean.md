---
id: 0769
title: "A cable that lost its link or its address is not \"clean\""
status: todo
priority: p1
size: m
depends: 0703
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23) with synthetic samples; the coordinator repeated the test with the same result. Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md), A22, A23, A24; rule M21.
Cable only, no link or no address for half of the session: "Monitoring a single path cleanly", up 100 %. The cable flaps 60 times beside a good Wi-Fi: "All monitored paths are healthy with no drops recorded." Only the coverage line shows the lost time. This is a healthy headline without data.

## Done when

- [ ] The first sentence names the time without link or address, and what to look at (cable, port, router power, DHCP). It blames nobody without evidence.
- [ ] A cable that was never plugged in stays "not measured", and a second adapter that the person pulled out on purpose is no fault. The table has: never, once at the end, once for hours, many short flaps, and the same with Wi-Fi beside it.
- [ ] Short flaps count as `link_change` events with their number. The limit is a named constant with its reason.
- [ ] The test `a31_e2e_carrier_loss` uses `LanDown`, which a real cable without link never gives. It uses real ticks.
- [ ] A state table comes first in the report: one row for each sequence, before code.
- [ ] Live and offline give the same answer. Every surface of AGENTS.md (headline, Markdown, pack, web text in English and Ukrainian, alerts) is named in the report.

## How to check

Each named case is a test with the exact headline, red without the change: samples through `PathClassifier`, `Analyzer` and `verdict::headline`. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained (AGENTS.md rule 3).

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0769-*.md`
