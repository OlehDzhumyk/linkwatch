---
id: 0582
title: CI and release build and publish the .rpm (owner-only files)
status: blocked
priority: p3
size: xs
depends: 0406
branch:
---

## Why

0406 added the `.rpm` build. CI and release wiring needs edits of owner-only files. Blocked: the owner applies the diff `.git/handover/0406-owner.diff` (main checkout) or allows it.

## Done when

- [ ] CI builds and checks the x86_64 and aarch64 `.rpm`; the release publishes them with SHA256SUMS.
- [ ] `docs/ops/release.md` and `docs/INSTALL.md` say it.
- [ ] One run on a real rpm host, or the task says why not.

## How to check

A release dry run.
