---
id: 0876
title: "The documents say what the program does today"
status: done
priority: p2
size: m
depends:
branch: t3/task-0876
---

## Why

The owner asked on 2026-12-26 for a check of all documents in stages. Four read-only checks found 100 false or missing statements (2 must).

## Done when

- [x] Each finding is corrected, in two groups (user, reference); the design documents are 0877 and 0878.
- [x] Another agent checked each changed sentence against the code.
- [x] Owned files: `CHANGELOG.md`, `README.md`, `docs/ANALYSIS-MAP.md`, `docs/CONTRACTS.md`, `docs/CVE-ANALYZER.md`, `docs/DEPLOYMENT-SCENARIOS.md`, `docs/DIAGNOSTICS-METHODS.md`, `docs/FEATURES.md`, `docs/HOST-ISOLATION-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `docs/INSTALL.md`, `docs/LIMITS.md`, `docs/ROADMAP.md`, `docs/SUPPORT-REPORT-DESIGN.md`, `docs/UI-DESIGN.md`, `docs/adr/0008-deterministic-gates.md`, `docs/design/ai-export.md`, `docs/design/feature-map.md`, `docs/design/platform-signals.md`, `docs/ops/ci-cache.md`, `docs/process/rules-map.md`, `examples/linkwatch.toml`, `testdata/golden/README.md`, this task file

## How to check

Documents only. The two musts need code: 0860 (`daily_max_age_days`) and 0875 (names of the site plan in a strict pack).
