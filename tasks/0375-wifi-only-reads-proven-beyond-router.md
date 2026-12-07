---
id: 0375
title: "The Wi-Fi-only rule of the pack reads the episode's proven-beyond-router fact"
status: todo
priority: p2
size: s
depends: 0357
branch:
---

## Why

Architecture review 10 f4 (2026-12-07, PLAUSIBLE, not tested): `crates/lw-core/src/pack_rules/wifi_only.rs:37`
`beyond_radio` copies the state set of `classify::proves_beyond_router` (`classify/evidence.rs:130`) and
leaves out the gateway evidence. After task 0357 a `WanDown` without a router answer does not prove
"beyond the router"; here it still counts as "not Wi-Fi-only". `Episode` does not expose the fact
(`ep.flags.gateway` exists only inside the stages).

## Done when

- [ ] A row first: a Wi-Fi `WanDown` episode with no router answer, cable measured at that time; say what
      the pack shows on master, and whether that is wrong (if not, close the task with the reason).
- [ ] If wrong: the pack reads one proven-beyond-router fact from analyze (no copied state set); the row passes.
- [ ] No stored or report format change, or stop and report. No golden change, or each entry explained.

## How to check

`ak check fast`; full CI; local golden check.
