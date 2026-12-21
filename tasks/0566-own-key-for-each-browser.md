---
id: 0566
title: Each browser gets its own key; revoke one full-access device
status: todo
priority: p1
size: m
depends: 0565
branch:
---

## Why

Today every full-access browser holds the shared owner token, so a lost phone cannot be revoked alone. Spec: §3 (`Caller`), §4. ADR 0021.

## Done when

- [ ] A full approval, the token form, `?token=` and the QR set a new `full` key. No `Set-Cookie` holds the owner token.
- [ ] `GET /` with an old cookie changes it to an own key until `old_cookie_until`; the other rows of the §4 table hold.
- [ ] Revoke of a `full` key ends its next request, its open live stream within 1 s, and the view keys that it approved. The guest masking does not change.
- [ ] An expired key gets the sign-in page. While `clock_synced` is not true, no key expires.
- [ ] `web devices` lists all keys (`web guests` stays), `web revoke` takes every kind, `--all` keeps `host` keys and ends old cookies. INSTALL, LIMITS and CHANGELOG say so.

## How to check

Rejects: any sign-in way answers a cookie that is equal to the owner token, or a revoked full key still reads `/api/live` after 2 s.

Route tests: one row per sign-in way and per row of the old-cookie table. A clock in a wrong year is one row.

Model: Opus (web auth).
