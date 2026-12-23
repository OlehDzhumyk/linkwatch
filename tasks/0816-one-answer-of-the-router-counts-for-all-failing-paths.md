---
id: 0816
title: "In one tick, a router answer on one failing path counts for the outage of all"
status: todo
priority: p2
size: s
depends: 0770
branch:
---

## Why

Answer 4 of the review of 0770 (`reviews/2026-12-23-0770-*`). The line of the provider fails. Two weak paths lose 10 % of the router replies each, in different ticks. Each path stays below the limit of 95 %, so the result is "router or beyond, not separated", medium. Before 0770 it was the line, high. A router that answers one path in a tick works in this tick.

## Done when

- [ ] A state table first: both paths weak; one weak; one path through another access point; a hang of the router radio only; a cable and a Wi-Fi. It shows if one answer can speak for the other path.
- [ ] If yes: the share is counted over ticks with an answer on any failing path; one rule for live and offline. If no: this file says why, and the task is dropped.
- [ ] Rows H1 to H10 of 0770 keep their results.
- [ ] The sentences with "nothing proves that the router answered through the whole outage" are true when two paths have answers in turn (review of 0770, round 2, f1). If the rule does not change, they say "no path proves that …" and "жоден шлях не доводить, що …".
- [ ] The table of differences in ADR 0027 has the case "our own speed test runs in the whole outage": live `all_ok_clean`, report `router_or_beyond` (round 2, f4).

## How to check

Each row is a test with the exact headline, red without the change. Full CI, then `scripts/verify-changed.sh` with the local fixtures.

Files you own: `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/i18n/**`, `src/web/ui/**`, `docs/adr/**`, `CHANGELOG.md`, `tasks/0816-*.md`
