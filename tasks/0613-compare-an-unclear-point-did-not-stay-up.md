---
id: 0613
title: "compare: a point with an unclear outage did not stay up"
status: done
priority: p1
size: s
depends:
branch: t3/task-0613
---

## Why

Points A and B on one network fail together for 20 s. A gets `network`. The channel of B is busy, so its episode is `inconclusive`. `compare` kept only network-caused episodes, so B read as "stayed online": the kind was `local_only` ("local Wi-Fi"), and `reconcile` changed the cause of A because of B. Found by reading in review 0405 r1, answer 8. Owner, 2026-12-22: "fix compare".

## The rule

`crates/lw-core/src/compare/stayed_up.rs` is the one place. It takes the share of the cluster in which a point is proven up: inside the session, outside its outages and its gaps. An outage takes at most its own length, also with the clock tolerance.

- "Up": at least 90 % (`limits::STAYED_UP_MIN_SHARE`) and no gap.
- "Partly up": less, but more than 10 % (`limits::PARTLY_UP_MIN_SHARE`).
- Both shares are estimates.

A is the point with the network-caused outage; B is the other point; C is a second point with a network-caused outage at the same time.

| What B did in the cluster | Takes part | Active | Kind with A only | Kind with A and C | Detail (A and C) | Effect in `reconcile` |
|---|---|---|---|---|---|---|
| up all the time | yes, `unaffected` | yes | `local_only`; `partial_overlap` when A has only DNS failures | `partial_overlap` or `band_specific` | "2 of 3 active observers failed" | B corrects a one-path layer |
| unclear for a part, up | yes, `unaffected` | yes | as above | as above | as above | B corrects only the episodes for which it was up too |
| unclear for a part, partly up | only as active | yes | no row | `partial_overlap`; `wifi_only_outage` when A has its own cable as proof and B measured no Wi-Fi | "2 of 3 active observers failed" | none |
| unclear for all of it, or up for 10 % or less | no | no | no row | `shared_outage` or `wifi_only_outage` | "all 2 active observers failed ..." | none |
| fault of the host, or of our own speed test | as unclear | as unclear | as unclear | as unclear | as unclear | as unclear |
| network fault | yes, `affected` | yes | `shared_outage` or `wifi_only_outage` | the same | "all 3 active observers failed ..." | B is no witness |
| unclear beside a network fault | yes, `affected` | yes | as "network fault" | as "network fault" | as "network fault" | B is no witness |
| gap: a hole above 15 s (or 5 ticks when longer), a restart above 5 s, a suspend | never "up"; partly up by its share | by its share | no row | as "partly up" or "unclear for all of it" | the same | none |
| shorter hole, tick with no result, short unplug | counts as up (limit, task 0622) | yes | as "up" | as "up" | as "up" | as "up" |
| session ended in the outage | by its share | by its share | by its share | by its share | by its share | by its share |

A polluted B takes no part in any row (M15). A third point that stayed up is a witness of its own. A row `not_confirmed` lists only points that stayed up; a polluted point that is left alone makes no row.

## Done when

- [x] A point that failed with an unclear, host or load cause is in no kind, tally or `unaffected` list, and corrects no cause for that time.
- [x] An unclear outage of 5 s in an outage of 2 hours does not remove the proof.
- [x] A point that was up for a part keeps the outage of two other points from being `shared_outage`.
- [x] The result does not depend on the order of the sessions.
- [x] The rule is in `docs/INCIDENT-ATTRIBUTION.md` and the change is in the CHANGELOG.

## Known limits

- Short holes, ticks with no result and some unplugs of a cable count as up: `docs/LIMITS.md`, task 0622.
- A point with one failed path is no witness, also when its own cable stayed up.

## How to check

`cargo test -p lw-core compare`: the tables in `compare/cluster_tests.rs` and `compare_tests.rs`.

Rejects: `reconcile` rewrites the cause of A because of B while B was down; B is ignored for 2 hours because of 5 s.
