---
id: 0439
title: web: a person without a token gets a sign-in page, the cookie has a lifetime, the token leaves the URL
status: done
priority: p0
size: s
depends:
branch: t3/w30-0439
---

## Why

Without a token the UI is one plain text 401. A person does not know where the token is (owner 2026-12-08: do this first).

## Done when

- [x] A request for the UI page without a valid token gives a sign-in page (EN and UK, plain words, how to get the token with sudo on the device, a field to paste it, no network data). API requests keep 401.
- [x] The token cookie has a lifetime (90 days, named constant with a reason).
- [x] After sign-in with `?token=`, the browser goes to the same URL without the token.
- [x] Access rule in the page and docs: the person who can run sudo on the device; others get the token from that person. `[web] view = "open"` stays opt-in.
- [x] Owned files: crates/lw-web/**, CHANGELOG.md, docs

Not in scope: `linkwatch web link`, one-time codes, QR, view-only invitations.

## How to check

Tests in `crates/lw-web`. Full CI passes.

## State table (with `[web] token` set; written before the code)

| Case | Request | Answer |
|---|---|---|
| No token, UI page | `GET /`, `/index.html`, any other non-API, non-asset path | 401, sign-in page (HTML, password field, no session or network data, no token) |
| No token, API | `GET /api/status` | 401 plain text, as today |
| No token, app assets | `GET /js/main.js`, `/style.css` | 401 plain text, as today (the app stays behind the token) |
| Sign-in assets | `GET /signin`, `GET /signin.css` | the page and its style, no token needed; they hold no data |
| Right `?token=` on a page | `GET /x?a=1&token=T&b=2` | 303, `Location: /x?a=1&b=2`, cookie `Max-Age` 90 days, `HttpOnly`, `SameSite=Lax` |
| `?token=` with path `//evil` | `GET //evil.example/?token=T` | 303, `Location: /evil.example/` (one leading slash: never another host) |
| Right `?token=` on an API path | `GET /api/status?token=T` | 200 data, cookie set as today (scripts keep working; no redirect) |
| Wrong `?token=` | `GET /?token=W` | 401 sign-in page with "this token is wrong"; no cookie; the token is not echoed |
| Old session cookie (no lifetime) | cookie = T | accepted; the next sign-in gives the 90-day cookie |
| Wrong cookie, right `?token=` | cookie = W, `?token=T` | 303 without the token, new cookie replaces the wrong one |
| Token rotation after sign-in | cookie = old T | page: sign-in page that says the saved token no longer works; API: 401 |
| Form sign-in | `POST /signin` (form: `token`, `next`) | right: 303 to `next` (checked: one leading `/`), cookie; wrong: 401 page, no cookie; cross-site (`Origin`, `Sec-Fetch-Site`): 403 |
| HEAD | `HEAD /`, `HEAD /?token=T` | as GET, no body |
| Phone, Ukrainian | `Accept-Language: uk-UA,uk;q=0.9,en;q=0.8` | Ukrainian page; `?lang=en` / `?lang=uk` switches |
| `view = "open"` | `GET` without token | as today: the app, read-only; `/signin` gives the page to sign in for control |
| No token configured | any | as today; `/signin` redirects to `/` |

Cookie `SameSite=Lax`, not `Strict`: the owner's helper and links from other apps open `/?token=` from
another site; with `Strict` the browser does not send the new cookie after the 303, and the person sees the
sign-in page again. Lax sends cookies only on top-level GET navigations; every control request is a POST
that also needs `Content-Type: application/json` and the same origin, so CSRF stays closed even with
`form-action 'self'` on the sign-in page. The cookie has no `Secure` flag: the UI is plain HTTP on a LAN.
