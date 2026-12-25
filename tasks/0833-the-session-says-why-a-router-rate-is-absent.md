---
id: 0833
title: "The session says why a WAN rate of the router is absent"
status: doing
priority: p3
size: s
depends: 0829
branch: t3/task-0833
---

## Why

Review of 0826, f4. A rate of the router is absent for about ten causes (the doc comment of `RouterSample::wan_rx_mbps`), and the session does not say which one. It is not one small closed field: each of the four rates has its own cause in the same poll (task 0829: a 0 in one counter takes only its own rate), and some causes are about this host (a sleep, a slow answer), others about the totals.

## Done when

- [ ] A decision first: one cause for each rate, or one for the poll with the counters that it is about. Is it an event at the first loss, or a field in each poll? State the size for one week at a poll each 15 s.
- [ ] The cause is a closed enum. Each cause in the doc comment of `wan_rx_mbps` has one value and one test. A `match` has no `_` arm.
- [ ] No name and no text blames the router or the network for a cause that this host can make: a sleep, and an answer that took too long.
- [ ] The bundle and the guest view follow the header of `crates/lw-store/src/evidence/redact.rs`. An older session has no cause: that means "not known".

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: `crates/lw-router/src/**`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-store/src/evidence/redact/records.rs`, `crates/lw-web/src/api/guest_view/records.rs`, `src/web/ui/src/api/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0833-*.md`
