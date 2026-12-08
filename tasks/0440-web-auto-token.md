---
id: 0440
title: install makes a web token in its own file, a device command shows and replaces it, new installs listen on the home network
status: doing
priority: p1
size: m
depends: 0439
branch: t3/w30-0440
---

## Why

With a manual token and a loopback listen address a person cannot open the UI from a phone (owner approved 2026-12-08, before 1.0).

## Done when

- [ ] Step 1: a short spec (Opus), owner yes before code. It states that the token file and cookie format can grow to named credentials without a break (see the access model design task).
- [ ] The install makes a random token (128 bits or more) in a separate file 0640 root:linkwatch. An existing token stays. A token in the config has priority.
- [ ] The install does not print the token (apt logs it). A device command shows and replaces it (name e.g. `sudo linkwatch web token`).
- [ ] With the automatic token a new install listens on the home network. Without a token a person sees only the sign-in page. An upgrade does not change the listen address of an existing config.
- [ ] The spec states the cost: plain HTTP, a device on the same network can capture the token.
- [ ] Owned files: docs/design/**

## How to check

Set by the spec.

## Owner decisions (2026-12-08)

- Spec docs/design/web-token.md: approved.
- Q1: yes, `sudo linkwatch web token --qr` in 1.0 (check the QR crate size and licence first).
- Q2: an upgrade from 0.x makes no token file and keeps loopback (as the spec says).
- Q3: router DNS names through a `[web] hosts` list after 1.0.

## Round 2 additions (coordinator, 2026-12-08)

- `web token` checks that the UI answers on the shown address; when it does not, it says "port busy, change [web] listen" in place of the address.
- `check` does not warn about a web port that the running service holds (`crates/lw-check/src/preflight_local.rs:102`).
- From 0439: an open UI tab goes to the sign-in page after a token change; `menu.read_only` (locale EN, UK) and `packaging/linkwatch.toml` name the sign-in page, not `/?token=`.

## Rounds (coordinator, 2026-12-08; owner: device access first)

- Round 1: token file, token holder, listen resolution, check line (t3/w31-0440).
- Round 2a, parallel: UI 401 to sign-in, texts, packaging/linkwatch.toml comments, INSTALL, LIMITS, ADR 0014 (t3/w31-0440b).
- Round 2b, after round 1: `linkwatch web token` (`--new`, `--yes`, `--qr`, port answer check); postinst makes the file through `linkwatch web token --new --yes --quiet` (one writer of the format); postrm purge; check-deb; deploy/install.sh; `check` web port held by the service.
- From round 2a (2026-12-08), for round 2b: `GET /signin` uses `next` through `safe_next` and the language link keeps it; an open `/api/live` stream ends within 2 s of a token change (spec §6); old `?token=` texts in README.md, docs/FEATURES.md, docs/DEPLOYMENT-SCENARIOS.md, docs/UI-DESIGN.md; a menu text for the no-token case; `deploy/install.sh` copies a missing `deploy/linkwatch.toml` (check).
