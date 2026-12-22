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

`stayed_up` (`crates/lw-core/src/compare/stayed_up.rs`) is the one rule. "Up" below: proven up for at least 90 % of the cluster (`limits::STAYED_UP_MIN_SHARE`, an estimate). A is the point with the network-caused outage; B is the other point.

| What B did in the cluster | Takes part | Active | Kind (A and B only) | Detail | Effect in `reconcile` |
|---|---|---|---|---|---|
| up all the time | yes, `unaffected` | yes | `local_only`; `partial_overlap` when A has only DNS failures | "only A failed while 1 other observer(s) stayed online" | B corrects a one-path layer of A |
| unclear for all of it | no | no | no row | none | none |
| unclear for a part, up for less than 90 % | no | no | no row | none | none |
| unclear for a part, up for 90 % or more | yes, `unaffected` | yes | as "up all the time" | as "up all the time" | B corrects only the episodes of A during which B was up (90 % of the episode) |
| fault of the host, or of our own speed test | as unclear | as unclear | as unclear | as unclear | as unclear |
| network fault | yes, `affected` | yes | `shared_outage` or `wifi_only_outage` | "all 2 active observers failed ..." | B is no witness |
| unclear beside a network fault | yes, `affected` | yes | as "network fault" | as "network fault" | B is no witness |
| gap in the recording (any length, as before) | no | no | no row | none | none |
| session ended in the outage, up for less than 90 % | no | no | no row | none | none |

A polluted B takes no part in any row (M15). With a third point C the result is the one of A and C alone. A row `not_confirmed` uses the same rule: a point that did not stay up is not listed in it, and a polluted point that is left alone makes no row.

## Done when

- [x] A point that failed with an unclear, host or load cause is in no kind, tally or `unaffected` list, and corrects no cause for that time.
- [x] An unclear outage of 5 s in an outage of 2 hours does not remove the proof.
- [x] The result does not depend on the order of the sessions.
- [x] The rule is in `docs/INCIDENT-ATTRIBUTION.md` and the change is in the CHANGELOG.

## Known limits

- Time without a link (an unplugged cable) is not in the data that `compare` reads, so such a point still counts as up.
- A point with one failed path is no witness, also when its own cable stayed up.

## How to check

`cargo test -p lw-core compare`: the tables in `compare/cluster_tests.rs` and `compare_tests.rs`.

Rejects: `reconcile` rewrites the cause of A because of B while B was down; B is ignored for 2 hours because of 5 s.
