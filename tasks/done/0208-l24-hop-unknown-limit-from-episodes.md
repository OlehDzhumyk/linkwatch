---
id: 0208
title: L24: the "ISP hop unknown" limit fires when any beyond-the-router outage had no known hop (review 5, must fix)
status: done
priority: p1
size: s
depends: 0124
branch: t3/task-0208-isp-hop-unknown-limit
---

## Why

Opus review 5 (756f448..ec7a641). `sb_isp_hop_unknown` uses `HopKnown::ever()`, one flag for the
whole session (`analyze/engine.rs:364`, `stages/masking.rs:56`), while episodes use the hop state
per run. If the hop answers once in any run, the limit is off and "0 line/ISP" has no warning.
Failing inputs (synthetic): (a) the fixture `live_tests::write_hop_change` (hop A answers 0..50 s,
note for hop B at 55 s, B never answers, both paths WanDown 100..160 s): `session_blinds` is empty;
(b) run r1 of 1 h with answers, run r2 of 6 days with none and 30 WanDown incidents.

Fix: fire when a network-caused episode that is beyond the router (`Verdict::is_beyond_router`) has
the hop unknown; decide it after `cap_polluted`; remove `HopKnown::ever` and `BlindInput::isp_hop_seen`.

Model: Opus. Kind: behaviour change.

## Done when

- [x] Inputs (a) and (b) are rows in the `m16_*` tests that fail on master. Golden diff explained per entry.

## How to check

`TARGET_VOLUME=lw-target-0208 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `testdata/golden/**`, `docs/**`, `CHANGELOG.md`, `tasks/done/0208-*.md`.

## Result

- M16 reads `EpFlags::isp_known` per episode (network-caused, beyond the router by layer verdict or
  by `wan_down` state/onset), after `cap_polluted`. `HopKnown::ever` and `BlindInput::isp_hop_seen` are gone.
- Golden diff: none (no fixture has an outage beyond the router with the hop known once and unknown later).
- Open: the text of `sb_isp_hop_unknown` still says "was never found" (Rust, `locale_en.ts`,
  `locale_uk.ts`); with this rule the hop can be found earlier. The locale files are outside this task.
