---
id: 0475
title: Browser sign-in on plain HTTP: send a real Origin (Referrer-Policy same-origin)
status: in-progress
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

- [ ] Step 0: prove the cause. Log or test the real headers of a browser POST to `/signin` on plain HTTP
      (Origin and Sec-Fetch-Site). Put the result in the task file. If the cause is another one, stop and report.
- [ ] The sign-in page, the pairing page and the web server default send `Referrer-Policy: same-origin`
      (header and `<meta name="referrer">`), not `no-referrer`.
- [ ] A form POST with `Origin: http://<this host>` and no `Sec-Fetch-Site` is accepted (sign-in, pairing, JSON auth).
- [ ] `Origin: null` with no `Sec-Fetch-Site`, `cross-site`, `same-site` or `none` stays refused. The 0468 rows stay.
- [ ] A test that the token is not in a `Referer` to another origin: the policy value is the guard (no `unsafe-url`, no `origin-when-cross-origin`).
- [ ] Real browser check on the lab: sign in at `/signin` over plain HTTP gives 303 and the cookie.
- [ ] CHANGELOG `Unreleased` / Fixed: one line.
- [ ] Owned files: crates/lw-web/src/access.rs, crates/lw-web/src/signin.rs, crates/lw-web/src/signin_tests.rs, crates/lw-web/src/pairing_pages.rs, crates/lw-web/src/pairing_route_tests.rs, crates/lw-web/src/lib.rs, crates/lw-web/src/api/auth.rs, CHANGELOG.md, this file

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

## Notes

- Review risk: `same-origin` sends the full URL in `Referer` to the same site. The sign-in page URL has no token
  (the token goes in a POST body). Check that no page puts the token in a URL (`/?token=` in docs/INSTALL.md:153).
- Model: Opus (security rule, unknown cause until step 0).
