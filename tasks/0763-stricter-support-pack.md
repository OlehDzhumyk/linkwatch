---
id: 0763
title: "The report for the provider and the landlord hides addresses and Wi-Fi names by default"
status: todo
priority: p1
size: s
depends:
branch: t3/task-0763
---

## Why

Source: [docs/design/feature-map.md](../docs/design/feature-map.md), K15. The pack goes to other people, but `standard` shows more than a guest of the web page sees.

Owner, 2026-12-25: yes. The support report hides IP addresses and Wi-Fi names by default. Do it before 0670 and 0673 are merged.

## Done when

- [ ] The default for these two readers is `strict`. A person can still choose `standard`; the text says what it shows.
- [ ] A table test has each kind of address and name, in English and Ukrainian.
- [ ] No value of 0670, 0673 or 0682 enters `standard` before this task is done.
- [ ] INSTALL and FEATURES say the new default.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying".

Scope 2026-12-26 (coordinator): the web API and the web dialog have their own default `standard`, so they change too. This is a privacy default, not UI work.

Files you own: `crates/lw-support-report/src/**`, `src/main.rs`, `src/cli/**` (only the default), `crates/lw-web/src/api/**` (the support report), `src/web/ui/**` (the dialog), `docs/ui/support.md`, `docs/INSTALL.md`, `docs/FEATURES.md`, `CHANGELOG.md`, `tasks/0763-*.md`
