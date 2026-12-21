# 0017. Guest credentials in a service-written file

* Status: accepted
* Changed in part by [0021](0021-own-key-for-each-browser-full-access-only-on-the-host.md) (proposed): file version 2 also holds `host` and `full` keys, so the
  rule "no file content can make an owner credential" ends. The role table stays
* Date: 2026-12-09

## Context

Task 0443 step 3. Design: [web-pairing.md](../design/web-pairing.md) §8, §9, §12 rows G1-G10.
A guest (a second phone, a technician) needs view-only access that the owner can revoke alone.
The owner token stays in the root-owned token file; the service runs as `linkwatch` and cannot
write that file (ADR 0016, owner decision §14 Q2).

## Decision

Guest (view-only) credentials live in `<data_dir>/web-guests.toml`, a file that only the service
writes (mode 0600, atomic). The file holds the SHA-256 of each guest secret, never the secret.

* A claim of a view approval makes a new 26-char secret (`a-z2-7`, 130 bits) and sets it as the
  `linkwatch_token` cookie (90 days, `HttpOnly`, as the owner cookie). Only its hash is written.
* The file names its owner: the first 16 hex of the SHA-256 of the owner token. An entry counts only
  while that value equals the current owner token, so a new owner token ends every guest, also when
  the service was stopped. The next write empties the list.
* The reader accepts only `version = 1`, `kind = "view"`, known keys, unique names, at most 20
  entries. Any other content is a bad file: no guest has access, the owner keeps access.
* The guard gives each request a role (table below) and refuses `View` before the handler runs.
* The owner lists and revokes guests: `GET /api/credentials`, `POST /api/credentials/revoke`,
  `sudo linkwatch web guests`, `sudo linkwatch web revoke <name>|--all`.
* `lw-web` does not import `lw-config`: the binary gives the reader, the writer and the list check
  as function pointers (`GuestsStore`), as for the token file.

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

## Consequences

* The token file stays root-owned and holds only the owner token; the service never writes it.
* A guest cannot widen access: it cannot approve, revoke, list guests or change state, and no file
  content can make an owner credential (`kind` other than `view` makes the file bad).
* A revoke works at the next request, and an open live stream ends within 1 s.
* The guests file is not in a session folder and not in the support pack.
* New direct dependency: `sha2` 0.10 (MIT/Apache-2.0), already in `Cargo.lock` through other crates.

## Alternatives not chosen

* One file for all kinds (access-model.md §3 v2): the service would write a root-owned file with
  the owner secret, or root would write for each guest (owner question 2, 2026-12-08).
* Guest secrets in plain text: a leak of the data directory would give access.
* A list of guest-closed routes: a later POST route would be open for guests until someone adds it.
