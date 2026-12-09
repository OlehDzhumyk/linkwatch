---
id: 0468
title: Browser sign-in fails: Origin null under no-referrer
status: done
priority: p1
size: s
depends:
branch: t3/w68-0468
---

## Why

Browser sign-in to the web UI always fails with "cross-origin request refused" (owner, lab, `/signin?lang=en`, normal browser).
Earlier sign-in tests used curl with no `Origin` header, so nobody saw it.

Cause (checked by the owner's session):

1. The sign-in page sends `Referrer-Policy: no-referrer` (crates/lw-web/src/access.rs:226 and the meta tag in crates/lw-web/src/signin.rs:261). Seen with curl on the lab.
2. Under that policy, a browser sends `Origin: null` on a form POST (Fetch spec, "append a request Origin header").
3. `same_origin` (crates/lw-web/src/api/auth.rs:89) cannot parse `null` and returns false. `signin::submit` (signin.rs:356) refuses.
4. `pairing_routes.rs:296` and the API auth path use the same check.

Keep the no-referrer policy: the token must not leak in `Referer`.

## Done when

- [x] `Origin: null` is accepted only with `Sec-Fetch-Site: same-origin`. `same-site`, `cross-site`, `none` and no `Sec-Fetch-Site` stay refused.
- [x] Any other `Origin` keeps the host check.
- [x] Sign-in, pairing and the API auth path all use the one rule in `same_origin`.
- [x] Tests with real browser headers, red on the base.
- [x] CHANGELOG `Unreleased` / Fixed: one line.
- [x] Owned files: crates/lw-web/src/api/auth.rs, crates/lw-web/src/signin.rs, crates/lw-web/src/signin_tests.rs, crates/lw-web/src/pairing_routes.rs, crates/lw-web/src/pairing_route_tests.rs, CHANGELOG.md, this file

## How to check

- Form POST with `Origin: null`, `Sec-Fetch-Site: same-origin` and the right token -> 303 and the session cookie.
- `Origin: null` with `Sec-Fetch-Site: cross-site`, `same-site`, or no `Sec-Fetch-Site` -> refused.
- `Origin: http://evil.example` -> refused.
- On the lab after deploy: sign in from a browser at `/signin`.

## State table

One rule, `same_origin` (`crates/lw-web/src/api/auth.rs`). Sign-in (`POST /signin`), pairing form
(`POST /pair`, also needs an `Origin` header) and JSON POST auth (`require_post_auth`) give the same
answer; "refused" is 403.

| Origin | Sec-Fetch-Site | Result |
| --- | --- | --- |
| `null` | `same-origin` | accepted (sign-in page under `no-referrer`) |
| `null` | `same-site` (another port, same host) | refused |
| `null` | `none` | refused |
| `null` | missing | refused |
| `null` | `cross-site` | refused |
| `NULL` (case) | `same-origin` | refused (browsers send lower case) |
| `http://<this host>` | `same-origin` | accepted |
| `http://evil.example` | `same-origin` | refused |
| missing (curl) | missing | accepted for sign-in and JSON; refused for `POST /pair` (needs `Origin`) |
