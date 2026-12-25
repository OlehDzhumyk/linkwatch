---
id: 0763
title: "The report for the provider and the landlord hides addresses and Wi-Fi names by default"
status: blocked
priority: p2
size: s
depends:
branch:
---

## Why

Source: [docs/design/feature-map.md](../docs/design/feature-map.md), K15. Blocked: the owner decides (HANDOFF section 4, #12). The pack goes to other people, but `standard` shows more than a guest of the web page sees.

Owner, 2026-12-25: yes. The support report hides IP addresses and Wi-Fi names by default. Do it before 0670 and 0673 are merged.

## Done when

- [ ] The default for these two readers is `strict`. A person can still choose `standard`; the text says what it shows.
- [ ] A table test has each kind of address and name, in English and Ukrainian.
- [ ] No value of 0670, 0673 or 0682 enters `standard` before this task is done.
- [ ] INSTALL and FEATURES say the new default.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-support-report/src/**`, `src/cli/**` (only the default), `docs/INSTALL.md`, `docs/FEATURES.md`, `CHANGELOG.md`, `tasks/0763-*.md`
