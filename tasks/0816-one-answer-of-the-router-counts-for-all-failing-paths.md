---
id: 0816
title: "In one tick, a router answer on one failing path counts for the outage of all"
status: done
priority: p2
size: s
depends: 0770
branch: t3/task-0816
---

## Why

Answer 4 of the review of 0770 (`reviews/2026-12-23-0770-*`). The line of the provider fails. Two weak paths lose 10 % of the router replies each, in different ticks. Each path stays below the limit of 95 %, so the result is "router or beyond, not separated", medium. Before 0770 it was the line, high. A router that answers one path in a tick works in this tick.

## Done when

- [x] A state table first: both paths weak; one weak; one path through another access point; a hang of the router radio only; a cable and a Wi-Fi. It shows if one answer can speak for the other path.
- [x] If yes: the share is counted over ticks with an answer on any failing path; one rule for live and offline. If no: this file says why, and the task is dropped.
- [x] Rows H1 to H10 of 0770 keep their results.
- [x] The sentences with "nothing proves that the router answered through the whole outage" are true when two paths have answers in turn (review of 0770, round 2, f1). If the rule does not change, they say "no path proves that …" and "жоден шлях не доводить, що …".
- [x] The table of differences in ADR 0027 has the case "our own speed test runs in the whole outage": live `all_ok_clean`, report `router_or_beyond` (round 2, f4).

## How to check

Each row is a test with the exact headline, red without the change. Full CI, then `scripts/verify-changed.sh` with the local fixtures.

Files you own: `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/i18n/**`, `src/web/ui/**`, `docs/adr/**`, `CHANGELOG.md`, `tasks/0816-*.md`

## State table (made before the code)

Harness: `two_path_turns.rs`, live classifiers and analyzer. "Open" is `router_or_beyond`, medium. In each row the
line fails for 200 s. "In turn" is 10 % lost router replies on each path, in different ticks.

| Row | Case | Today | Wanted | Does one answer speak for the other path, and why |
|---|---|---|---|---|
| H1 | Both weak, losses in different ticks | open | line, high (`line_part`) | Yes. The same router answered in the same second, so it did not hang in that second |
| H2 | Both weak, losses in the same ticks | open | open | No. In these ticks nobody has an answer |
| H3 | One weak, one good | line, high (`line_part`) | the same | Not needed. The good path has the proof alone |
| H4 | One path through an access point or a repeater that bridges | open | line, high | Yes. The gateway is the same router. A repeater that routes has its own gateway: H6 |
| H5 | The router radio hangs, the cable has answers | cable 100 %: `line_part`; cable 90 %: open | the same | The cable answers count for the Wi-Fi, but the Wi-Fi has none for the cable: 90 % together |
| H6 | Different gateways | open | open | No. Another router says nothing about this one |
| H7 | The path with the answer works in this tick | open | open | No. The internet answers there, so the tick is no tick of a line outage |
| H8 | The paths start to fail at different times | open | line, high | Yes, but only in the ticks in which both fail |
| H9 | The only answer is in a tick of our own speed test or scan | open | open | No. ADR 0010: such a tick is no evidence, for its own path and for others |
| H10 | Three paths | open | same router: line, high; three routers: open | As H1 and H6, for each group with one gateway |
| Control | The router hangs in the last half | open | open | No path has an answer there |

What the data shows: each sample has the gateway address, the own address and the prefix of its path (`Sample::link`).
It has no MAC of the gateway. So "the same router" is: the same gateway address and the same subnet, both known. This
is step 3 of `target_network::same_target`. Limit: two routers of two lines can have the same private address and
subnet. Then an answer of one can fill a tick of the other. This needs two lines that fail
at the same time; ADR 0027 names it as a cost.

Review round 1: the share counts over the longest outage. Rows E, A and F of the review (a short outage beside a
longer one with a silent router) are `router_or_beyond`; tests are in `two_path_turns.rs`.

Result: the rule changes. The sentences `*_part` say "not every path proves alone", because in H1 no path has the
proof alone. The sentences of `router_or_beyond` say "no path proves": two paths with different gateways can still
have answers in turn (H6).
