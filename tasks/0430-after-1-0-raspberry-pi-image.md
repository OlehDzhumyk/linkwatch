---
id: 0430
title: After 1.0: ready Raspberry Pi image
status: todo
priority: p3
size: m
depends: 0419
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I13; the first start is 0798. Decision D4 (HANDOFF section 4, #5) replaces the Wi-Fi form below: Raspberry Pi Imager sets the Wi-Fi, and linkwatch never reads its password.
Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 step 2, gap G13. Owner 2026-12-08: technical home user first; a ready
Raspberry Pi image after 1.0, with first-boot Wi-Fi setup (design 3.1). Secret risk: the Wi-Fi password
must go only to the OS network manager. Model: Opus (image build, signing). Kind: packaging.

## Done when

- [ ] A design note: base image, first-boot setup (Wi-Fi join, token, `listen`), update path, signing.
- [ ] A release step builds the image from the release `.deb`; `docs/INSTALL.md` gets a Raspberry Pi section.
- [ ] First-boot Wi-Fi setup (for example a setup access point or a local web form) that hands the network name and password to the OS network manager. The credentials are never stored in linkwatch files, logs, sessions, bundles or packs, and never printed; the form runs only until the OS has joined the network.
- [ ] Test: the image boots in an emulator in CI and `linkwatch check` gives no FAIL.
- [ ] Owned files: packaging/pi-image/**, docs/INSTALL.md, .github/workflows/release.yml, CHANGELOG.md, tasks/0430-*.md

## How to check

Release dry run; boot test.
