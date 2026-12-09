# 0017. Guest credentials in a service-written file

* Status: draft
* Date: 2026-12-09

## Context

Task 0443 step 3. Design: [web-pairing.md](../design/web-pairing.md) §8, §9, §12 rows G1-G10.
A guest (a second phone, a technician) needs view-only access that the owner can revoke alone.
The owner token stays in the root-owned token file; the service runs as `linkwatch` and cannot
write that file (ADR 0016, owner decision §14 Q2).

## Role table (written before the code)

The guard gives every request one role: `Owner` (bearer, cookie or `?token=` equal to the owner
token), `View` (a `linkwatch_token` cookie whose SHA-256 is in the guests file, while the file
names the current owner token) or `Anonymous`. `Access::Open` (no token) gives `Owner` to every
request, as before (control stays off by `NO_TOKEN`; no guest exists). `Access::Locked` gives no
`View`: the owner fingerprint is unknown, so no guest entry can be trusted.

| Route group | Owner | View | Anonymous |
|---|---|---|---|
| `GET`/`HEAD` status, report, sessions, limits, UI files (`/`, `/js/*`) | 200 | 200 | sign-in page or 401 (200 with `view = "open"`) |
| `GET /api/control` | 200, `access: "owner"` | 200, `enabled: false`, `off: "view_only"`, `access: "view"` | as above, `access: "open"` only in `Access::Open` |
| `GET /api/live` (SSE) | stream; ends on an owner token change | stream; ends within 1 s of a revoke or an owner token change | as above |
| `GET /api/pair*`, `/api/credentials*` | 200 | 403 `view-only access` (guard) | 401 |
| `GET /pair?code=` | Allow page | "not owner" page (handler) | "not owner" page |
| `POST /api/control/session`, `/api/router/*`, `/api/start-check` | handler rules | 403 `view-only access` (guard, before the handler) | 401 |
| `POST /pair`, `/api/pair/approve`, `/api/credentials/revoke` | handler rules | 403 `view-only access` (guard) | 401 / 403 (handler) |
| any other method on any path | handler rules | 403 (guard) | 401 |
| `GET /signin`, `/signin.css`, `/signin.js`, `/signin/pair/*` | public | public | public |
| `POST /signin` (paste the owner token) | public | public: a guest may sign in as the owner with the token | public |

Rules: the guard decides `View` before any handler runs, for every method except `GET` and `HEAD`,
with no list of routes to keep (a later POST route is closed for guests without a change here).
The one exception is `POST /signin`: it changes no state, it only checks a pasted owner token.

Hard cases:

| Case | Answer |
|---|---|
| Revoke while a guest SSE stream is open | the stream ends within `LIVE_TOKEN_CHECK` (1 s) |
| 21st approve as view | 409 at the approval; a race at the claim gives the claim page an error, no cookie |
| Duplicate name | 409 at the approval (and at the claim) |
| The guests file changes during a request | the guard reads it at most once per `TOKEN_FILE_RECHECK_S`; the request uses the role it got |
| The owner token changes (`web token --new`, also while the service is stopped) | the file names the old owner: every entry is ignored; the next write empties the list |
| Guests file with `kind = "owner"`, an unknown key, `version = 2` | bad file: no guest has access, the owner keeps access, `check` WARN |
