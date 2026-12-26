---
id: 0763
title: "The report for the provider and the landlord hides addresses and Wi-Fi names by default"
status: blocked
priority: p1
size: s
depends:
branch: t3/task-0763
---

## Why

Source: [docs/design/feature-map.md](../docs/design/feature-map.md), K15. The pack goes to other people, but `standard` shows more than a guest of the web page sees.

Owner, 2026-12-25: yes. The support report hides IP addresses and Wi-Fi names by default. Do it before 0670 and 0673 are merged.

## Done when

- [x] The default for these two readers is `strict`. A person can still choose `standard`; the text says what it shows.
- [x] A table test has each kind of address and name, in English and Ukrainian.
- [x] No value of 0670, 0673 or 0682 enters `standard` before this task is done.
- [x] INSTALL and FEATURES say the new default.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying".

Scope 2026-12-26 (coordinator): the web API and the web dialog have their own default `standard`, so they change too. This is a privacy default, not UI work.

Files you own: `crates/lw-support-report/src/**`, `src/main.rs`, `src/cli/**` (only the default), `crates/lw-web/src/api/**` (the support report), `src/web/ui/**` (the dialog), `docs/ui/support.md`, `docs/INSTALL.md`, `docs/FEATURES.md`, `CHANGELOG.md`, `tasks/0763-*.md`

## Blocked by

Two files outside the owned list need one line each; without them two tests are red.

- `testdata/compat/cli.txt`: remove `support-report --redact default=standard`. The default now depends on the reader, so the option has no fixed one. The test asks for an owner decision for each removed line.
- `crates/lw-web/src/guest_trace_tests.rs`, `a_guest_gets_no_home_value_from_the_support_report`: add `&redact=standard` to the URL. The test checks that the owner still sees the planted values; the owner now sees them only by choice.

## Follow-ups

- `docs/DEPLOYMENT-SCENARIOS.md` (D9b) and `docs/ROADMAP.md` still say that `standard` is the default.
- In a strict pack, two sessions of one point are "Point A" and "Point B" in the table and the comparison, while the before/after line names only the first. It was so before this task, but strict is now the default.
- A strict pack hides in notes only the names that the sessions store, in any letter case. A name with another ending (a Ukrainian case form), or a name that no session has, stays.
