---
id: 0726
title: "Console 10: one internet speed test for the home, on the better meter"
status: dropped
priority: p3
size: m
depends: 0719
branch:
---

## Why

Several meters each test the internet. The owner wants no overload, and the meter that measures better must do it (2026-12-21).
Blocked: two devices must run for a week first. Without their data nobody knows how often the tests meet and which meter is better.
Specification: section 6, "The rule of 0726" of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] The console gives the turn to one meter. The others do not test while they hear from the console. No console for one interval: each meter tests as today.
- [ ] The choice is a pure function with a table test: cable before Wi-Fi; out are Observer Trust not clean, no answer in the last hour, on battery when the platform gives it.
- [ ] A change only when another meter was better for 24 hours. Test: a meter that is better for 23 hours, then worse, then better changes nothing.
- [ ] A pin by hand wins. The pinned meter is gone: the automatic choice holds, and the list says so. It is back: the pin holds again.
- [ ] The list shows the chosen meter and the reason.
- [ ] The report of a meter without the turn says "not tested here", and not "no speed test worked".
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host.

Files you own: `crates/lw-run/src/meters/**`, `crates/lw-run/src/background.rs`, `crates/lw-core/src/**` (one new file for the choice), `src/cli/meters.rs`, `CHANGELOG.md`, `tasks/0726-*.md`

## Dropped

Owner yes, 2026-12-23 (docs/design/feature-map.md, section 4). Two devices meet in about 0.1 % of the cases, and a wrong choice costs more than it saves.
