---
id: 0567
title: Command linkwatch web open; only the host gives full access
status: doing
priority: p1
size: m
depends: 0575
branch: t3/task-0567
---

## Why

Owner decision 2A of task 0564. A browser on the measuring computer signs in with a one-time link. Spec: §2, §3, §5. ADR 0021. Same release as 0565, 0566 and 0575.

## Done when

- [ ] `sudo linkwatch web open` prints a link to `127.0.0.1` (60 s, one use). It starts no browser. It writes the code to no log. It sends the owner token only through the check of 0575.
- [ ] Peer and local address go through `to_canonical()` before each compare (`listen = "[::]"`: `::ffff:127.0.0.1` is loopback).
- [ ] `/open` works only for a host peer and gives a `host` key. A `host` key from another peer is not signed in.
- [ ] A 5th `host` key replaces the `host` key with the oldest use (§8 item 6). It never replaces a `full` or `view` key.
- [ ] A `host` key has the host column of §3 on `POST /api/credentials/revoke`: any key, `all` and `old_sign_ins`. From another peer it has none.
- [ ] A `full` approval without a host request gets 403, in `/pair`, in the API and in both modes. `web approve` still gives full access.
- [ ] A POST with a cookie and no `Origin` gets 403. A POST from another port of the same host name gets 403.
- [ ] `web revoke --all` keeps `host` keys: its text (`src/cli/web_guests.rs`, `src/main.rs`, CHANGELOG) says so again (review 0566 f3).
- [ ] An old cookie of a client that drops `Set-Cookie` cannot fill the key list: a cap or a rate limit for the change of old cookies to keys (review 0566 f2).
- [ ] The sign-in page shows the command first for a host peer with a loopback `Host` (EN, UK).

## How to check

Rejects: a loopback request with a `full` key, or with no key, can approve full access or make a link (the proxy case).

Route tests with a set peer and local address: host key, full key, Bearer, no key × loopback, own address, LAN.

Model: Opus (web auth).
