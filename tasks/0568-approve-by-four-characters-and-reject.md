---
id: 0568
title: Approve by the first 4 characters; reject a device (service)
status: doing
priority: p1
size: m
depends: 0567
branch: t3/task-0568
---

## Why

The access page must not get the codes: else the typed code proves nothing. Spec: §5 "Access page" and "QR".

## Done when

- [ ] Live codes differ in their first 4 characters. `match` and `approve` take 4 or 8 characters; the reading rules of `Code::parse` hold (`o` is `0`).
- [ ] `GET /api/pair` gives codes only to a Bearer host request. Other owners get an id, label, address, path and age. `Anonymous` gets 401, also with `view = "open"`.
- [ ] `reject` ends the request, the waiting page says so (EN, UK), and the address gets no new code for 10 min. The token form still works. A loopback address is not blocked.
- [ ] The state table of ADR 0016 has the rows of `rejected`, written before the code.

## How to check

Rejects: an answer of `/api/pair*` to a cookie request holds a code (the waiting browser still sees its own code on its page), or 4 characters approve a device that is already approved or expired.

Pure table tests in `pairing_tests.rs`, route tests for the answers.

Model: Opus (web auth).
