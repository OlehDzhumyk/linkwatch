---
id: 0865
title: "One function says if a signal was observed, and if not, why"
status: todo
priority: p2
size: m
depends: 0755, 0864
branch:
---

## Why

Owner 2026-12-26 ([docs/design/analysis-concept.md](../docs/design/analysis-concept.md), step S2). 6 of the 16 open analysis tasks have one cause: a value that nobody read counts as a value (0629, 0769, 0771, 0775, 0799, 0857).

## Done when

- [ ] One pure function in `lw-core`: signal, path and time give "observed" or "not observed" with the reason. It reads the signal set, `reader_state`, the gaps, `not_seen` and the hold time.
- [ ] The rules of today call it. The report lists each rule and what it did before with a value that was not read.
- [ ] A result changes only where a value was not read. Each golden change has its explanation.
- [ ] Hide one signal in each golden session (check K5): the result never blames the network more, and never another party.
- [ ] Hide one path of each session with two paths (check K4). The report counts the false blames of today.
- [ ] After it, 0769, 0771, 0775 and 0799 are checked: closed, smaller, or unchanged.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures.

Files you own: named in the brief
