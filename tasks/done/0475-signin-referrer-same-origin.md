---
id: 0475
title: Browser sign-in on plain HTTP: send a real Origin (Referrer-Policy same-origin)
status: done
priority: p1
size: s
depends:
branch: t3/w71-0475
---

## Why

Task 0468 did not fix browser sign-in on the lab. Real Chromium, `http://lab.local:8080/signin`,
correct token: `POST /signin` gives 403 "cross-origin request refused" (checked 2026-12-09, 17:41 UTC).

Likely cause (not yet proven; the request headers were not seen):

1. `http://lab.local` is not a secure context (`window.isSecureContext` is false).
2. Chromium sends no `Sec-Fetch-*` headers to such an origin. Only HTTPS and `localhost` get them.
3. Under `Referrer-Policy: no-referrer` the form POST carries `Origin: null` and no `Sec-Fetch-Site`.
4. The 0468 rule accepts `Origin: null` only with `Sec-Fetch-Site: same-origin`. So it refuses.

The 0468 tests send `Sec-Fetch-Site: same-origin` by hand. A browser on plain HTTP does not.

Fix (owner chose it, 2026-12-09): change the policy from `no-referrer` to `same-origin`.
The browser then sends the real `Origin` on a same-origin POST, and the host check in `same_origin`
accepts it. A request to another site gets no `Referer`, so the token still does not leak.

Do not accept `Origin: null` without `Sec-Fetch-Site`: pages in a sandbox or `data:` URL send it too.

## Done when

- [x] Step 0: prove the cause. Log or test the real headers of a browser POST to `/signin` on plain HTTP
      (Origin and Sec-Fetch-Site). Put the result in the task file. If the cause is another one, stop and report.
- [x] The sign-in page, the pairing page and the web server default send `Referrer-Policy: same-origin`
      (header and `<meta name="referrer">`), not `no-referrer`.
- [x] A form POST with `Origin: http://<this host>` and no `Sec-Fetch-Site` is accepted (sign-in, pairing, JSON auth).
- [x] `Origin: null` with no `Sec-Fetch-Site`, `cross-site`, `same-site` or `none` stays refused. The 0468 rows stay.
- [x] A test that the token is not in a `Referer` to another origin: the policy value is the guard (no `unsafe-url`, no `origin-when-cross-origin`).
- [x] CHANGELOG `Unreleased` / Fixed: one line.
- [x] Owned files: crates/lw-web/src/access.rs, crates/lw-web/src/signin.rs, crates/lw-web/src/signin_tests.rs, crates/lw-web/src/pairing_pages.rs, crates/lw-web/src/pairing_route_tests.rs, crates/lw-web/src/lib.rs, crates/lw-web/src/api/auth.rs, CHANGELOG.md, tasks/done/0475-signin-referrer-same-origin.md

## How to check

- Form POST, `Origin: http://lab.local:8080`, `Host: lab.local:8080`, no `Sec-Fetch-*`, right token -> 303 and cookie.
- Same POST with `Origin: http://evil.example` -> 403.
- `Origin: null`, no `Sec-Fetch-Site` -> 403.
- `curl -sI /signin` shows `referrer-policy: same-origin`.
- Lab, real browser, plain HTTP: sign-in works.

## Step 0 result (2026-12-10)

Headless Brave 1.101 (Chromium) on macOS. A throwaway header-echo server on the Mac LAN address
`http://<lan-ip>:18475` (not `localhost`; not a secure context). The page submits a form to itself
on load. Headers of each `POST`:

| Page policy (header and `<meta>`) | `Origin` | `Sec-Fetch-*` | `Referer` |
|---|---|---|---|
| `no-referrer` | `null` | none | none |
| `same-origin` | `http://<lan-ip>:18475` | none | `http://<lan-ip>:18475/same-origin` |

This matches the "Likely cause": on plain HTTP there is no `Sec-Fetch-Site`, so the 0468 rule
refuses `Origin: null`. Under `same-origin` the browser sends the real `Origin`, and the host check
of `same_origin` accepts it.

## State table (hard cases)

Policy `same-origin` on every response (`secured`, crates/lw-web/src/access.rs) and in the
`<meta>` of the sign-in and pairing pages.

| Case | Answer | `Referer` after it |
|---|---|---|
| Form POST `/signin`, `Origin: http://<Host>`, no `Sec-Fetch-*`, right token | 303 + cookie | none to another origin |
| The same with `Origin: http://evil.example` | 403, no cookie | - |
| `Origin: null`, no `Sec-Fetch-Site` | 403 (0468 rule stays) | - |
| `POST /pair` and `POST /api/pair/approve`, owner, real `Origin` only | 200, approved | - |
| `/?token=<right>` on a page | 303 to the URL without the token | the next request has no token in `Referer` (redirect target has none) |
| `/?token=<wrong>` | 401 sign-in page at that URL | its asset and form requests send `Referer` to this host only; the server logs no `Referer` |
| `?token=` on an API path | the data or 401 plain text; no sub-requests | none |
| External link from the UI | - | none (`same-origin`; the links also have `rel="noreferrer"`) |
| Safari without Fetch Metadata (0468 r1 f4) | accepted by its real `Origin` | - |

## Decisions

- One constant `REFERRER_POLICY` in `access.rs` for the header; the two `<meta>` tags repeat the
  literal (they are HTML text). The tests assert the exact value `same-origin`, so `unsafe-url`,
  `origin-when-cross-origin` or `no-referrer-when-downgrade` fail them.
- `same_origin` is unchanged: only its comment changed.
- docs/FEATURES.md does not name `no-referrer`, so it has no change.
- The lab browser check moved from "Done when" to Follow-ups: the brief gives it to the
  coordinator after the merge, and a `done` task has all its boxes checked.

## Follow-ups

- Lab: a real browser signs in at `/signin` over plain HTTP (303 and the cookie). For the
  coordinator after the merge.
- docs/design/web-token.md:151 still says `Referrer-Policy: no-referrer` (not an owned file).

## Notes

- Review risk: `same-origin` sends the full URL in `Referer` to the same site. The sign-in page URL has no token
  (the token goes in a POST body). Check that no page puts the token in a URL (`/?token=` in docs/INSTALL.md:153).
- Model: Opus (security rule, unknown cause until step 0).
