---
id: 0375
title: "The Wi-Fi-only rule of the pack reads the episode's proven-beyond-router fact"
status: done
priority: p2
size: s
depends: 0357
branch: t3/w12-pack-on-base
---

## Why

Architecture review 10 f4 (2026-12-07, PLAUSIBLE, not tested): `crates/lw-core/src/pack_rules/wifi_only.rs:37`
`beyond_radio` copies the state set of `classify::proves_beyond_router` (`classify/evidence.rs:130`) and
leaves out the gateway evidence. After task 0357 a `WanDown` without a router answer does not prove
"beyond the router"; here it still counts as "not Wi-Fi-only". `Episode` does not expose the fact
(`ep.flags.gateway` exists only inside the stages).

## Done when

- [x] A row first: a Wi-Fi `WanDown` episode with no router answer, cable measured at that time; say what
      the pack shows on master, and whether that is wrong (if not, close the task with the reason).
- [x] If wrong: the pack reads one proven-beyond-router fact from analyze (no copied state set); the row passes.
- [x] No stored or report format change, or stop and report. No golden change, or each entry explained.

Done (stack w12-pack, 2026-12-08). On the base the pack did not say Wi-Fi-only for a Wi-Fi
`WanDown` with no router answer beside a cable that stayed up, but said it for the same outage with
the proof (the one-path correction names it `wifi_problem`, ADR 0010 rule 4). So the base was wrong.
The fact is `Episode::failed_beyond_radio` (stage `cross_path`): no new field, no format change.
A proven outage is not Wi-Fi-only when the network match is `Unknown`; on the same network
ADR 0010 rule 4 still makes it a Wi-Fi fault, as before.
Review round 1, f1: an unproven `isp_down` or `wan_down` now needs a cable of another session on a
`Same` or `Likely` network (`pack_rules/wifi_only.rs:can_disprove`). With an unknown network it
fails closed, as ADR 0010 says.

## How to check

`ak check fast`; full CI; local golden check.
