---
id: 0370
title: "The report names a dead DNS server among working ones"
status: blocked
priority: p2
size: s
depends: 0311
branch: t3/w9-ingest
---

## Why

Task 0311 (stack w7-evidence, 2026-12-07) kept the verdict `AllOk` for one dead server among working
ones and put the case on the "cannot see" list (task 0313). The report still does not name the dead
server. The data is in the samples (`ProbeResult::server`). A new message code needs EN and UK locale
keys, which were owned by stack w7-alerts at that time.

## Done when

- [x] A finding or note code (for example `f_dns_server_dead`) names the server that failed every
      query while another server answered; it reaches Markdown, support pack and web UI in EN and UK.
- [x] The verdict stays `AllOk`; no episode, no network incident (a direct test).
- [ ] No urgent alert (a direct test). Not tested: alerts are made in `lw-run` from the live verdict,
      outside the files of this task; no alert code reads the findings.
- [x] A server dead only for part of the session: the rule is written and tested.
- [x] The 0313 list no longer names the case, or names only what is still not seen.

## How to check

`ak check fast`; full CI; local golden check (no golden change, or each entry explained).

## Blocked

Only the open box above: the direct alert test needs `crates/lw-run`, which another stack owns
(2026-12-07). The code and the other checks are complete.

## Rule

1. Per server, over all paths of the session: queries and answers (samples with `dns.server`).
   An answer always counts. A lost query counts only when the path reached the internet in the
   tick (state `ok`, `degraded` or `dns_down`). A lost query during our own speed test, scan or
   scan tail, or on a late host, does not count.
2. A server is named (`f_dns_server_dead`, args `server`, `n`) when it got at least
   `MIN_DNS_SERVER_QUERIES` queries and answered none, while another server answered at least once.
3. A server that answered once is not named. That case is on the 0313 list.
4. The finding changes no verdict, episode, incident or alert: no code reads it.

Limit: a support pack of two or more sessions shows the findings of the comparison, so this
finding is not in it (the same as the other per-session findings).

## Hard cases

Rows of `lw-session/src/tests/dns_servers.rs`.

| Case | Result |
|---|---|
| One of two servers dead all session | named, `AllOk`, no episode |
| Answers 400 s, then fails every query for 200 s | not named |
| Dead for 200..400 s | not named |
| No server dead | no finding |
| Both servers dead for 200 s | none named, verdict `Dns` |
| The only configured server dead | not named (no other answered), verdict `Dns` |
| One server seen on two paths, 5 queries each | named, `n` = 10 |
| 9 queries, all failed | not named |
| Lost only during our own speed test | not named |
| Dead server, one path never linked | named, `n` counts the linked path only |
| The list changes to one server as the line fails (review r1 f1) | not named, verdict `LineProblem` |
| Dead server, then a line outage | named, `n` counts the queries before the outage |
| Dead server, then both servers dead for 200 s | named, `n` counts the `dns_down` ticks too |
