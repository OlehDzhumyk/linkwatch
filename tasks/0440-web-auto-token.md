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
