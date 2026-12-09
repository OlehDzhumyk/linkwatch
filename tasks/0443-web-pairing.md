---
id: 0443
title: pairing: approve a new browser by code and QR; guest view access
status: done
priority: p1
size: m
depends: 0440
branch: t3/w33-0443-spec
---

## Why

Owner 2026-12-08: a person never types a token by hand; no permanent project infrastructure (no relay, no name service). The first device signs in with the terminal QR (0440 round 2b). A second browser needs a way in without the token text. A guest needs view-only access.

## Done when

- [x] Step 1: spec (Opus) in `docs/design/web-pairing.md`, owner yes: the sign-in page shows a short code and a QR; the owner approves from a signed-in browser (scan, "Allow") or with `sudo linkwatch web approve <code>`; the waiting page signs in by itself; the code lives 5 min and works once; approve as full or view-only.
- [x] Step 2 (before 1.0): approve as full access (owner only). Branch t3/w38-0443-s2, ADR 0016.
- [x] Step 3 (before 1.0, own branch after step 2): guest view-only access (named credentials, 0441 v2). Branch t3/w49-0443-s3, ADR 0017.
- [x] The token field stays as a fallback only.
- [x] Owned files: docs/design/**

## How to check

Set by the spec: docs/design/web-pairing.md §12 (test rows), §13 (manual LAN check).

Step 1 spec written 2026-12-08 (t3/w33-0443-spec), owner yes. Step 2 done 2026-12-08 (t3/w38-0443-s2). Step 3 done 2026-12-09 (t3/w49-0443-s3).

## Owner decisions (2026-12-08)

- Pairing before 1.0; guest mode right after it in its own branch (coordinator recommendation accepted).
- Spec §14: yes to all three (full approval gives the owner token; guests in a service-written file; guest cookie 90 days, revoke by name).
