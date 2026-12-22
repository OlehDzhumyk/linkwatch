---
id: 0596
title: A right credential passes during the wrong-token wait
status: doing
priority: p2
size: s
depends: 0567
branch: t3/task-0568
---

## Why

Review 0567 r1, finding s3; older than that branch. After 10 wrong tokens in one minute, the guard answers 429 to each request with a credential from that address, also a right one. A local program, or a client of a proxy on the measuring computer, has the address of the commands. So it can stop `web open`, `web approve`, `web devices` and `web revoke` again and again. LIMITS says it now.

The wait was a choice: a peer that waits must not learn whether a guess is right (`token_guard_tests::a_waiting_peer_does_not_slow_another_peer`). A key of a browser has 130 random bits, so a guess does not find it. An own `[web] token` can be as short as 16 characters.

## Done when

- [ ] The rule for a right key (cookie) and for a right owner token as Bearer during the wait is chosen, with its reason, in the module doc of `token_guard`.
- [ ] The commands on the measuring computer work while wrong tokens come from the same address.
- [ ] A guess loop on a short `[web] token` is not faster than today: wrong tokens still get 429, and the number of guesses that get an answer per minute stays at 10 for one address.
- [ ] LIMITS and INSTALL ("Web UI security") say the new rule.

## How to check

Rejects: during the wait, a client can try more than 10 owner tokens in one minute and see which one is right.

Table test in `token_guard_tests.rs`: address that waits, new address x right key, right Bearer, wrong Bearer, right token in the form, no credential.

Model: Opus (web auth).
