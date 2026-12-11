---
id: 0494
title: "Wrong-token limit: no cookie count on the public sign-in paths; true doc for many addresses"
status: done
priority: p1
size: s
depends: 0493
branch: t3/implement-task-0494
---

## Why

Review 0493 r2 (reviews/2026-12-10-0493-claude-opus-5-5-r2.md, verdict merge) found 2 shoulds and 1 nit.
A stale cookie (after `web token --new`, or a removed guest) is counted on `GET /signin` and
`GET /signin.css`. With a full table this gives 429 on the sign-in form itself (f2), and in a
browser each typo counts twice because the 401 page loads `/signin.css` (f3). The `peer_key` doc and
web-token.md §6 say a peer with many addresses meets a full table; the code does not bound it (f1).
Kind: security fix, small. Model: Sonnet.

## Done when

- [x] f2+f3: a cookie is not counted on the public sign-in paths (`public_path`, crates/lw-web/src/access.rs). Test: table full of waiting entries, a new address with a stale cookie gets the sign-in form (not 429) on `GET /signin` and `GET /signin.css`.
- [x] f3: the old-cookie test sends a `GET /signin.css` with the old cookie between the typed tries; 5 typos give 5 counts, no wait.
- [x] f1: the `peer_key` doc and docs/design/web-token.md §6 say that a peer with many addresses is not bounded and that the token length (130 random bits) is the defence. Optional code: `make_room` drops only ended windows.
- [x] CHANGELOG line in the report.

## How to check

`cargo test -p lw-web token_guard` and the sign-in tests; `FULL=1 ak ci remote` GREEN.
