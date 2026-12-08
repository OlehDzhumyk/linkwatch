---
id: 0401
title: Now view counts only network-caused episodes, from a server flag
status: doing
priority: p2
size: s
depends: 
branch: t3/w20-0401
---

## Why

Arch review 14 f1 (should CONFIRMED, .git/handover/1-0-arch-review-14.md): `src/web/ui/src/now.ts:134` counts an episode when origin is not observer and it is not load-provoked; `report.ts:24-25` copies is_load_provoked with the literal 45.0 (`analyze/limits.rs:37` LOAD_EPISODE_MAX_S). The core rule `Episode::is_network_caused` (`analyze/mod.rs:126-127`) also needs a network attribution. An Inconclusive episode gets origin Network (`stages/facts.rs:67-73`): the Now view counts it in bad tone, while report, Markdown and support pack do not. Kind: behaviour fix (surface agreement). Model: Sonnet.

## Done when

- [ ] The server sends per episode `network_caused` and `load_provoked` (from the core rule); ts-rs bindings and api-fields updated.
- [ ] now.ts and report.ts read the flags; the 45.0 literal and the UI copy of the rule are gone.
- [ ] A row: an Inconclusive episode is not counted in the Now view; red on base.

## How to check

`ak check fast`; full CI; UI check and build.
