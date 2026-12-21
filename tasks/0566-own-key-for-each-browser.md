---
id: 0566
title: Each browser gets its own key; revoke one full-access device
status: done
priority: p1
size: m
depends: 0565
branch: t3/task-0566
---

## Why

Today every full-access browser holds the shared owner token, so a lost phone cannot be revoked alone. Spec: §3 (`Caller`), §4. ADR 0021. **Same release as 0567; never release 0566 alone**: a phone can still give full access until 0567.

## Done when

- [x] A full approval, the token form, `?token=` and the QR set a new `full` key. No `Set-Cookie` holds the owner token.
- [x] `GET /` and `GET /pair` with an old cookie change it to an own key until `old_cookie_until`. An approval with an old cookie gets 403. The other rows of the §4 table hold.
- [x] Revoke of a `full` key ends its next request, its open live stream within 1 s, and the view keys that it approved. The guest masking does not change.
- [x] `POST /api/credentials/revoke` follows §3. A `full` key, an old cookie or Bearer from another address revokes `view` keys and its own key only; a `host` key, another `full` key and `all` give 403 and change nothing. Bearer from a host peer revokes all kinds.
- [x] `{"old_sign_ins": true}` on the same route ends the old cookies at once, also with a clock that is not synced. Only a host request can do it.
- [x] An expired key gets the sign-in page. While `clock_synced` is not true, no key expires and `old_cookie_until` is not written.
- [x] `web devices` lists all keys (`web guests` stays), `web revoke` takes every kind, `--all` keeps `host` keys and ends old cookies. INSTALL, LIMITS and CHANGELOG say so.

Also (0565 follow-ups): `docs/INSTALL.md` still says at most 20 guests (now 36). In `guest_tests.rs` the "unknown key" row also lacks `expires`; make that row fail for the unknown key only. A version 1 file is not rewritten until the first write.

## How to check

Rejects: any sign-in way answers a cookie that is equal to the owner token, a revoked full key still reads `/api/live` after 2 s, or a `full` key revokes another `full` or a `host` key.

Route tests: one row per sign-in way and per row of the old-cookie table; revoke: caller × target kind. A phone with an old cookie that opens `/pair` first: the revoke of the phone ends the view key too. A clock in a wrong year is one row.

Model: Opus (web auth).
