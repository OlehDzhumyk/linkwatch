---
id: 0622
title: "compare: short holes count as up, and the text for no overlap is wrong"
status: todo
priority: p2
size: s
depends: 0613
branch:
---

## Why

Review 0613 r1, f3 and f5:
- `SessionResult::gaps` holds only holes above 15 s (or 5 ticks when that is longer), restarts above 5 s and suspends. A shorter hole, a tick with no result, and a cable without a link beside an active second path count as up in `compare` (`crates/lw-core/src/compare/stayed_up.rs`). The analyzer counts this time per path (`Coverage`), but it keeps no times.
- The web UI says "No incidents overlap in time." (`cmp.no_corr`) when point A failed and point B was unclear at that time. The outages did overlap; the comparison only cannot judge them.
- Review 0613 r2 f4: the detail "only a failed while 1 other observer(s) stayed online" (`kind.rs`) does not name a third point that was unclear for a part. That point is active, but the text does not count it.
- "The cable stayed up" has a second rule in the support pack: `cable_stayed_up` in `crates/lw-core/src/pack_rules/wifi_only.rs`.

## Done when

- [ ] `analyze` gives the spans of each path without a result or a link, bounded in memory, and `stayed_up.rs` takes them out of the proven time.
- [ ] No golden file of a session changes, or each change is explained.
- [ ] The text for a comparison without a row is true when a point failed and the other one was unclear, in `locale_en.ts` and `locale_uk.ts`.
- [ ] The detail of a `local_only` row is true when a third point was up only for a part.
- [ ] The support pack and `compare` use one rule for "stayed up", or the task says why they must differ.
- [ ] The row in `docs/LIMITS.md` and the text in `docs/INCIDENT-ATTRIBUTION.md` agree with the new rule.

## How to check

Rows in `compare/cluster_tests.rs`: a hole of 10 s and an unplugged cable beside active Wi-Fi, each at the time of an outage of 10 s of another point.

Rejects: the cable of B was out for all of the outage of A, and the result is still `local_only`.
