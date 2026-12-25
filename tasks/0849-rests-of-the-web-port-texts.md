---
id: 0849
title: "Rests of the web port texts: a closed connection, the true cause, tests"
status: doing
priority: p2
size: s
depends: 0830
branch: t3/task-0846
---

## Why

Review of 0830, round 1 (`reviews/*-0830-*-r1.md`, f1 to f6). The code measures correctly. In two rare cases a text names a wrong cause.

## Done when

- [x] f1: the service closes the connection after the request with the token, and gives no answer. The text says that a change can be done already. It does not name a busy port.
- [x] f3: the text, `docs/LIMITS.md` and `docs/INSTALL.md` say that the bind can fail for another reason, and point to the journal line "web UI not available" for the cause.
- [x] f2: a test is red when the start signal ends before the bind, and a test is red when it ends only with the server.
- [x] f4: Linux without systemd gets no `systemctl` step, or `docs/LIMITS.md` says it.
- [x] f5, f6: tests for "a stop wins over READY" and for the slow connect.

## How to check

Each test is red with its mutation from the review (M1, M2, M4, M8). Do it after 0846 or together with it: both change `src/cli/web_down.rs`.
