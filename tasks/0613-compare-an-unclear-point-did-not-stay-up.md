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

- "Up": all paths of the point together, at least 90 % (`limits::STAYED_UP_MIN_SHARE`) and no gap.
- "Partly up": not "up", but one measured path by itself has more than 10 % (`limits::PARTLY_UP_MIN_SHARE`). The path was also really up, without the tolerance, for more than 2 tolerances (`PARTLY_UP_MIN_TOLERANCES`) or for half of the cluster (`PARTLY_UP_MIN_SHARE_OF_SHORT`).
- All these limits are estimates.

A is the point with the network-caused outage; B is the other point; C is a second point with a network-caused outage at the same time.

| What B did in the cluster | Takes part | Active | Kind with A only | Kind with A and C | Detail (A and C) | Effect in `reconcile` |
|---|---|---|---|---|---|---|
| up all the time | yes, `unaffected` | yes | `local_only`; `partial_overlap` when A has only DNS failures | `partial_overlap` or `band_specific` | "2 of 3 active observers failed" | B corrects a one-path layer |
| unclear for a part, up | yes, `unaffected` | yes | as above | as above | as above | B corrects only the episodes for which it was up too |
| unclear for a part, partly up | only as active | yes | no row | `partial_overlap`; `wifi_only_outage` when A has its own cable as proof and no Wi-Fi path of B was partly up | "2 of 3 active observers failed" | none |
| one path down for all of it (any cause that is no network fault), the other path up | only as active | yes | no row | as "partly up" | "2 of 3 active observers failed" | none |
| every path unclear for all of it, or up for 10 % or less, or only for the difference of the clocks | no | no | no row | `shared_outage` or `wifi_only_outage` | "all 2 active observers failed ..." | none |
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
- [x] A path that was up counts beside a failed path of the same point (review r2 f1).
- [x] A clock difference in a short common outage is no time in which a point was up (review r2 f2).
- [x] The result does not depend on the order of the sessions.
- [x] The rule is in `docs/INCIDENT-ATTRIBUTION.md` and the change is in the CHANGELOG.

## Known limits

- Short holes, ticks with no result and some unplugs of a cable count as up: `docs/LIMITS.md`, task 0622.
- A point with one failed path is no witness, also when its other path was up for all of the time. It counts as active, so two other failed points are "2 of 3". When only one other point failed, the comparison shows no incident.
- The other path counts only when the layer verdict of the failed path says that another path was fine, or when it has an outage of its own at that time. `analyze` gives no such verdict when the other path had no link for a part of the outage, so then it does not count.
- The end of a session has no clock tolerance: a session that ended 1 s before the end of the outage by its own clock counts as measured up to that second.
- In an outage that is not longer than about the clock tolerance, the difference of the clocks can be half of the cluster. Then a point with the same outage counts as partly up, and the kind is `partial_overlap`.
- A point that was up for 1 s of an outage of 3 s takes no part: the difference of the clocks explains that second.

## How to check

`cargo test -p lw-core compare`: the tables in `compare/cluster_tests.rs` and `compare_tests.rs`.

Rejects: `reconcile` rewrites the cause of A because of B while B was down; B is ignored for 2 hours because of 5 s.
