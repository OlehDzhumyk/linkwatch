---
id: 0775
title: "A network with IPv6 only is not one long outage"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23) with synthetic samples; the coordinator repeated the test with the same result. Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md), A30.
Wi-Fi without an IPv4 address: "up 0.000 % of the time", one outage as long as the session. If IPv6 works, this is false. LIMITS names IPv6-only networks, but the headline does not.

## Done when

- [ ] No IPv4 address in the whole session, and IPv6 has an address and a router: "IPv4 is not there, IPv6 is not judged". No up time and no outage.
- [ ] An IPv4 address that was there and went away is an outage as today (control).
- [ ] Live and offline give the same answer. Every surface of AGENTS.md (headline, Markdown, pack, web text in English and Ukrainian, alerts) is named in the report.

## How to check

Each named case is a test with the exact headline, red without the change: samples through `PathClassifier`, `Analyzer` and `verdict::headline`. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained (AGENTS.md rule 3).

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/LIMITS.md`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0775-*.md`
