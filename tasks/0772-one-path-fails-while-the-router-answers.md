---
id: 0772
title: "Wi-Fi fails but the router answers over it: this is not \"the wireless hop\""
status: todo
priority: p2
size: m
depends: 0770
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23) with synthetic samples; the coordinator repeated the test with the same result. Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md), A26, A27.
The router answers over Wi-Fi in each bad tick, only the internet or only DNS fails there, and the cable is good. The headline says "issue is on the wireless hop". The radio carried the answers. A person moves the router for nothing.

## Done when

- [ ] The router answered over the failed path: the text says "the Wi-Fi link works, the way behind the router does not work for this path" and gives the usual causes (guest network, filter, address conflict).
- [ ] DNS fails on one path only: the text names DNS of this path, with and without a server class.
- [ ] A mixed episode (router silent in a part of it) keeps the answer of today. The share is the constant of ADR 0010.
- [ ] The same for the cable, with Wi-Fi good.
- [ ] A state table comes first in the report: one row for each sequence, before code.
- [ ] Live and offline give the same answer. Every surface of AGENTS.md (headline, Markdown, pack, web text in English and Ukrainian, alerts) is named in the report.

## How to check

Each named case is a test with the exact headline, red without the change: samples through `PathClassifier`, `Analyzer` and `verdict::headline`. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained (AGENTS.md rule 3).

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0772-*.md`
