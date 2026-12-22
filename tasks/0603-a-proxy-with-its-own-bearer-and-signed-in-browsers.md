---
id: 0603
title: "A proxy that adds its own Bearer does not lock out signed-in browsers"
status: done
priority: p3
size: s
depends: 0568
branch: t3/task-0603
---

## Why

Review 0568 r2 (`reviews/2026-12-22-0568-claude-opus-5-6-r2.md`), findings N5 to N7. Found by reading, not on a real proxy.
A reverse proxy adds `Authorization: Bearer <its own token>` to each request. Two browsers behind it have good `full` keys. Requests that alternate between them count as wrong each time (`crates/lw-web/src/access.rs`: `Creds::wrong`, `given_values`, `must_wait`). After 10 counts both browsers get 429, each minute again. In 1.1 a request with an owner key was never counted.

## Done when

- [x] Beside a `full` or `host` key, a wrong Bearer or `?token=` is not compared and not counted, and the key goes on during the wait. So nothing is tested, and the rule of 0596 holds.
- [x] A page load with `?token=` still drops the token from the URL. A right Bearer of the host commands keeps its host right.
- [x] The same token value two times in one request counts as one value (N7).
- [x] The limit of 10 tries holds with two parallel requests, or the module doc of `token_guard` says "about 10" with the reason (N6).

## How to check

Rejects: a request with a key learns if an owner token beside it is right.

Rows in `token_guard_tests.rs`: two keys with one foreign Bearer, 20 requests in turn; key plus `?token=`; host Bearer; the same value two times.

Model: Opus (web auth).

Result: the table of all cases is in the module doc of `crates/lw-web/src/token_guard.rs`. Box 4: the limit is exact, because the look at the limit and the count are one step.
A `view` key: a token beside it is compared, because its person may sign in with the token; a wrong one counts and waits, so it is no free test.
