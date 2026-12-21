# 0016. Pairing by code: the new browser shows, the owner approves

* Status: accepted
* Changed in part by [0021](0021-own-key-for-each-browser-full-access-only-on-the-host.md) (proposed): a full approval gives an own key and is given only on the host;
  the owner's browser gets no codes. The state table stays, plus the end state `rejected`
* Date: 2026-12-08

## Context

Task 0443 step 2. Design: [web-pairing.md](../design/web-pairing.md) §1-7, §10-13. A second
browser must sign in without the token text, and with no project infrastructure (no relay, no
name service). The first device signs in with the terminal QR (`web token --qr`, task 0440).

## Decision

The new browser shows a code; the owner approves it.

* The sign-in page shows a code (`k7mq-2xfp`, 40 bits, Crockford base32) and a QR of
  `http://<Host>/pair?code=…`. The code is public. Only the browser that holds the wait secret
  (cookie `linkwatch_pair`, 130 bits) can claim the approval.
* The owner approves from a signed-in browser (`POST /pair`: owner cookie and an `Origin` equal to
  the `Host`) or with `sudo linkwatch web approve <code>` (`POST /api/pair/approve` with
  `Authorization: Bearer`, over the service's own listener).
* A claim gives the main owner token as the usual 90-day `HttpOnly` cookie (owner decision §14 Q1).
  The token is never in JSON, a log line or the command output.
* The table is in memory only (`pairing.rs`, pure: the caller gives the clock and the random bytes).
  A code lives 5 min and works once; an approval waits 60 s for its claim. 8 live entries in total,
  2 per IP.

Changes against the spec, with reasons:

* The pair cookie has `Path=/`, not `/signin`: the 401 sign-in page of any path (for example `/`)
  must see it, or a reload makes a new code. Its `Max-Age` is 360 s (code life plus the claim
  window), so an approval at 299 s can still be claimed.
* The token fingerprint of an approval is a keyed SipHash (`RandomState`, a new key per process),
  not the first 16 hex of SHA-256. It lives in memory only and is compared only in this process,
  so no new dependency is necessary (`sha2` comes with step 3).
* In `Access::Locked`, `POST /api/pair/approve` gets 401 from the guard (no token can be right)
  before the handler; `POST /pair` and `GET /pair` give 403 with the bad-token-file reason.

## State table (written before the code)

One waiting entry, in the service's memory. `now` is the time of the event. `life` = 300 s from
creation; `window` = 60 s from approval, and never after `life` + 60 s.

| State now | Event | Next state | Answer |
|---|---|---|---|
| (none) | `GET /signin` (or the 401 page) without a live pair cookie | Waiting | page with a new code; `Set-Cookie: linkwatch_pair` |
| (none) | the same, 3rd entry of one IP | Waiting | the oldest entry of that IP is Gone |
| (none) | the same, 3rd entry of one IP whose 2 entries are Approved | (none) | page with "too many waiting sign-ins" and the token field; no cookie; the approvals stay |
| (none) | the same, with a `Host` that `host_allowed` refuses (DNS rebinding) | (none) | page with the token field; no code, no QR, no cookie; `/signin/pair/done` claims nothing |
| (none) | the same, 9th live entry in total | (none) | page with "too many waiting sign-ins" and the token field; no cookie |
| Waiting | reload with its pair cookie | Waiting | the same code, no new entry |
| Waiting | approve (owner) | Approved | 200 / "Allowed" |
| Waiting | approve by a browser that is not signed in, or cross-site | Waiting | 401 / 403 |
| Waiting | status or claim (`/signin/pair/done`) | Waiting | `waiting`; no token cookie |
| Waiting | `now` ≥ life | Expired | status `expired`; approve 404 |
| Approved | approve again | Approved | 409 "already approved" |
| Approved | claim with its pair cookie, in the window, same token | Claimed (entry removed) | 303 + token cookie, pair cookie cleared |
| Approved | claim with another pair cookie, or none | Approved | no token cookie (`gone` for that cookie) |
| Approved | the token changed between approve and claim | Gone (entry removed) | `gone`, no cookie |
| Approved | `now` ≥ end of the window | Expired | `expired`, no cookie |
| Claimed | claim again with the same pair cookie | Gone | `gone`, no cookie |
| Expired | `now` ≥ life + 60 s | Gone (entry removed) | `gone` |
| any | service restart | Gone | `gone`: "The device restarted or the code was used" |
| – | `Access::Open` | – | no code on the page (redirect to `/`); approve 403 `NO_TOKEN` |
| – | `Access::Locked` | – | no code on the page; approve 403 (token file not valid) |

## Consequences

* Good: no token is typed or sent in a chat; a photo of the code or QR gives nothing; no new
  listener, file or dependency except `getrandom` and `qrcodegen` (already in the workspace) for
  `lw-web`.
* Bad / cost: one full approval cannot be revoked alone before 1.0; only `web token --new` ends
  every browser. A person who sends their own QR to the owner gets in if the owner presses
  "Allow": the Allow page shows the address and the user agent and says to allow only a browser in
  front of you. Plain HTTP: a device that captures traffic can read the cookies (web-token.md §6).

## Alternatives considered

* The owner's screen shows a QR with a one-time secret (access-model.md §5): whoever photographs it
  first gets in.
* Long-poll or SSE for the waiting page: a held connection per tab; a 2 s poll costs nothing.
* A Unix control socket or a drop file for the command: a new listener or a directory scan; the
  HTTP API already has the auth and the CSRF rule.
