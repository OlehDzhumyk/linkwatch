---
id: 0243
title: P5: before the release: the deploy recipe and packaging match the new crate layout
status: done
priority: p1
size: xs
depends: 0240
branch: t3/1-0-release-publish
---

## Why

Fable's self-review of 0213: the deploy recipe was not checked against the new layout. Check
`packaging/build-deb.sh`, `.github/workflows/release.yml` inputs, docs/INSTALL.md and the deploy
steps (release .deb, `dpkg -i --force-confold`). Build nothing on lab.

Scenarios: (1) the `.deb` holds the binary, config, service, sysctl file at the documented paths.
(2) an upgrade over 0.13.0 keeps the config and continues the session (postinst try-restart).

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [x] Paths checked (list shown); INSTALL.md matches; no step builds on lab.

## Result (2026-12-06, 1.0 coordinator)

- Defect found: the `.deb` unit had `Documentation=file:///usr/local/share/doc/...`; the package
  installs `/usr/share/doc/linkwatch/README.md`. `build-deb.sh` now maps every `/usr/local/` path.
- `packaging/check-deb.sh` checks each `.deb` in CI (`static` job) and in `release.yml`: binary
  `/usr/bin/linkwatch` 0755, unit `/usr/lib/systemd/system/linkwatch.service` 0644 with
  `ExecStart=/usr/bin/linkwatch ...` and an existing `Documentation=` file, `/etc/sysctl.d/90-linkwatch.conf`
  0644, `/etc/linkwatch/linkwatch.toml` 0640, both as conffiles, the three maintainer scripts,
  `Version` equal to `Cargo.toml`. On the old script: 2 FAIL lines; after the fix: OK.
- Docker (debian bookworm, a stub binary): install, edit the config, upgrade to a higher version
  with `--force-confold`: the edit stays, mode 640, group `linkwatch`; downgrade keeps it too;
  purge removes `/etc/linkwatch`. INSTALL.md §3 and §9 match. No step builds on lab.

## How to check

`TARGET_VOLUME=lw-target-0243 scripts/ci.sh --docker`.
Files you own: `packaging/**`, `docs/INSTALL.md`, `tasks/done/0243-*.md`.
