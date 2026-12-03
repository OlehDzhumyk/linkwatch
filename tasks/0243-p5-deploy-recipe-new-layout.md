---
id: 0243
title: P5: before the release: the deploy recipe and packaging match the new crate layout
status: todo
priority: p1
size: xs
depends: 0240
branch:
---

## Why

Fable's self-review of 0213: the deploy recipe was not checked against the new layout. Check
`packaging/build-deb.sh`, `.github/workflows/release.yml` inputs, docs/INSTALL.md and the deploy
steps (release .deb, `dpkg -i --force-confold`). Build nothing on lab.

Scenarios: (1) the `.deb` holds the binary, config, service, sysctl file at the documented paths.
(2) an upgrade over 0.13.0 keeps the config and continues the session (postinst try-restart).

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [ ] Paths checked (list shown); INSTALL.md matches; no step builds on lab.

## How to check

`TARGET_VOLUME=lw-target-0243 scripts/ci.sh --docker`.
Files you own: `packaging/**`, `docs/INSTALL.md`, `tasks/0243-*.md`.
