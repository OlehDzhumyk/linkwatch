---
id: 0441
title: design: access model: token kinds, rotation, accounts, sign-in without sudo, audit log
status: done
priority: p2
size: m
depends:
branch: t3/w30-0440
---

## Why

The owner wants a plan (2026-12-08): token kinds (owner, view-only, API), rotation and revocation, more than one account, sign-in without sudo (one-time link or QR, passkeys), an audit log (who, when, what).

## Done when

- [x] A design document only, no code. Code is after 1.0 (recommendation).
- [x] It states what the 1.0 token file and cookie format must have so that named credentials come later without a break.
- [x] Owned files: docs/design/**

## How to check

Owner yes.

## Owner decisions (2026-12-08)

- Before 1.0: only the automatic token (0440) and the sign-in page (0439). All other access work is after 1.0.
- Token kinds: owner, view-only, API. No more kinds.
- Named credentials ("phone", "technician"), one token each, so one can be revoked alone. No logins or passwords.
- Sign-in without sudo: a signed-in owner makes a one-time link or QR. First item after 1.0.
- The audit log (who, when, what) comes with named credentials.
- Passkeys: later, if at all (they need HTTPS with a trusted certificate and a domain name).
- Design docs/design/access-model.md §11 (2026-12-08): a one-time code gives view by default; `api` reads and starts a speed test; the audit log is a file first, a UI page later.
- Owner (2026-12-08): no permanent infrastructure run by the project (no name service, no relay). HTTPS only with a certificate that the person gives (`[web] tls`, after 1.0).
- Owner (2026-12-08): a person never has to type a token by hand; the token field is a fallback only. The sign-in page needs a QR way in, at least for a guest (view) mode.

## Outcome

Closed by the owner 2026-12-09 (questionnaire D7): access-model.md is written and decided; the 1.0 cookie format stays stable. No worker.
