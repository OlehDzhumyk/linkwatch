# 0016. Pairing by code: the new browser shows, the owner approves

* Status: draft
* Date: 2026-12-08

## Context

Task 0443 step 2. Design: [web-pairing.md](../design/web-pairing.md) §1-7, §10-13.

## State table (written before the code)

One waiting entry, in the service's memory. `now` is the time of the event. `life` = 300 s from
creation; `window` = 60 s from approval, and never after `life` + 60 s.

| State now | Event | Next state | Answer |
|---|---|---|---|
| (none) | `GET /signin` (or the 401 page) without a live pair cookie | Waiting | page with a new code; `Set-Cookie: linkwatch_pair` |
| (none) | the same, 3rd entry of one IP | Waiting | the oldest entry of that IP is Gone |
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
