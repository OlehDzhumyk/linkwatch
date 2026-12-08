---
id: 0439
title: web: a person without a token gets a sign-in page, the cookie has a lifetime, the token leaves the URL
status: todo
priority: p0
size: s
depends:
branch:
---

## Why

Without a token the UI is one plain text 401. A person does not know where the token is (owner 2026-12-08: do this first).

## Done when

- [ ] A request for the UI page without a valid token gives a sign-in page (EN and UK, plain words, how to get the token with sudo on the device, a field to paste it, no network data). API requests keep 401.
- [ ] The token cookie has a lifetime (90 days, named constant with a reason).
- [ ] After sign-in with `?token=`, the browser goes to the same URL without the token.
- [ ] Access rule in the page and docs: the person who can run sudo on the device; others get the token from that person. `[web] view = "open"` stays opt-in.
- [ ] Owned files: crates/lw-web/**, CHANGELOG.md, docs

Not in scope: `linkwatch web link`, one-time codes, QR, view-only invitations.

## How to check

Tests in `crates/lw-web`. Full CI passes.
