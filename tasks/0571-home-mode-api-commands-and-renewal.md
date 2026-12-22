---
id: 0571
title: Home mode: API, commands and renewed sign-in
status: done
priority: p1
size: m
depends: 0570
branch: t3/task-0571
---

## Why

At home a sign-in must not end while the device is used, and a host without a screen needs commands. Spec: §3, §6, §8 items 3 and 5.

## Done when

- [x] `GET` and `POST /api/home` follow the rights table. A guest gets the state only, no SSID, address or MAC. `Anonymous` gets 401, also with `view = "open"`.
- [x] On, a new router and decline need a host request. A `seen` hash of another network gets 409. An open, OWE, WEP or unknown Wi-Fi gets a reason and is not saved; "unknown" says when the next scan comes, or that `scan_s = 0` prevents it.
- [x] At home the first request of a day renews the key and the cookie with one file write. Not at home the end date stays.
- [x] In state `away`, `router_changed` or `unknown`, a phone cannot approve view access (§10, decision 1).
- [x] `sudo linkwatch web home` over `127.0.0.1` shows the best state of all paths, not `away`. `web home on` and `web home off` work, with `yes` or `--yes`. INSTALL and LIMITS say what home mode does and does not do. The commands send the owner token only through the check of 0575.
- [x] `web home` names a permanent neighbour entry of the router as the cause of `unknown` (review 0570 g1). The rule is a pure function with a test row (g3).
- [x] One failed read of a good record is tried again, without a change of the file (review 0570 f4).
- [x] `linkwatch check` does not say "not active" while the running service keeps its last good token (review 0570 g2). LIMITS names the 1-minute limit, also for Wi-Fi roaming (g4).

## How to check

Rejects: a request without a key gets any answer at home that it does not get when the mode is off (the choice "everyone" is 0576, and is off here), or `web home on` turns "everyone" on.

Route tests: right × state, with `view = "open"` for `Anonymous`. Renewal: two parallel requests, next day, clock not synced.

Model: Opus (web auth).
