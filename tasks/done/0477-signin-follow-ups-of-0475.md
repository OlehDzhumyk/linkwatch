---
id: 0477
title: "Sign-in follow-ups of 0475: strip ?token= on /signin, exact status rows, other-port refusal row"
status: done
priority: p2
size: xs
depends: 0475
branch: t3/w81-0477
---

## Why

Review 0475 r1 (reviews/2026-12-10-0475-claude-opus-5-5-r1.md), nits f2-f5.

## Done when

- [x] f2: `/signin?token=<right>` redirects (303) to `/signin` or signs in, so the 2 s poll of signin.js does not send the token in `Referer` (same host only today).
- [x] f3: signin_tests.rs:277 asserts the exact status per row (the cookie row is 200, the others 401).
- [x] f4: a refusal row for the same host on another port (`Origin: http://127.0.0.1:1`) in signin_tests.rs and pairing_route_tests.rs.
- [x] Owned files: crates/lw-web/src/access.rs, crates/lw-web/src/signin.rs, crates/lw-web/src/signin_tests.rs, crates/lw-web/src/pairing_route_tests.rs, CHANGELOG.md, tasks/done/0477-signin-follow-ups-of-0475.md

## Coordinator (not this branch)

- f5: the lab browser check includes one JSON control action (`fetch` POST); CHANGELOG line names it if it was fixed by 0475.

## How to check

Full CI on the CI host.
