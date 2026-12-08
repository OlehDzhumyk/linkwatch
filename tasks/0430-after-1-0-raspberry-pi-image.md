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

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 step 2, gap G13. Owner 2026-12-08: technical home user first; a ready
Raspberry Pi image after 1.0. Model: Opus (image build, signing). Kind: packaging.

## Done when

- [ ] A design note: base image, first-boot setup (Wi-Fi join, token, `listen`), update path, signing.
- [ ] A release step builds the image from the release `.deb`; `docs/INSTALL.md` gets a Raspberry Pi section.
- [ ] Test: the image boots in an emulator in CI and `linkwatch check` gives no FAIL.
- [ ] Owned files: packaging/pi-image/**, docs/INSTALL.md, .github/workflows/release.yml, CHANGELOG.md, tasks/0430-*.md

## How to check

Release dry run; boot test.
