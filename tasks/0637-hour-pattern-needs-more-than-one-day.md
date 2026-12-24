---
id: 0637
title: "The pattern \"outages start in one hour\" needs more than one day"
status: todo
priority: p2
size: s
depends: 0636
branch:
---

## Why

A report said "21 of 22 outages start between 12:00 and 12:59". 19 of them were in one half hour of one day.
`pt_hour` and `pt_evening` (`crates/lw-core/src/analyze/detect.rs`) do not count days, so one event reads as a daily habit.
The evening speed finding has such a limit already (`EVENING_SPEED_MIN_DAYS`).
`f_evening_rtt` has no limit of days too: one slow evening gives "ISP congestion", and the support pack can use it for a request to the provider
([docs/design/feature-interaction.md](../docs/design/feature-interaction.md), S11).

## Done when

- [ ] One constant "it repeats" (3 local days, with a reason) for `pt_hour`, `pt_evening`, `f_evening_rtt` and `f_evening_speed`. This task owns it; 0227 uses it.
- [ ] One slow evening gives no `f_evening_rtt` and no request to the provider (red on master).
- [ ] No single day gives most of the drops of the pattern. A row with 19 drops on one day and 2 on another gives no pattern (red on master).
- [ ] A real daily pattern stays. Each changed golden entry is explained.

## How to check

Table test; the checks of AGENTS.md "Verifying"; the local-Docker check with the private sessions.
