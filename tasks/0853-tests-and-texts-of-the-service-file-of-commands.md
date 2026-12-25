---
id: 0853
title: "Tests and texts: each command reads the service file"
status: todo
priority: p2
size: s
depends: 0758
branch:
---

## Why

Review of 0758, round 1 (`reviews/*-0758-*-r1.md`, f1 to f7). The code is right, but a wrong path of the service file passes all tests and brings the defect of 0758 back.

## Done when

- [ ] f1: a test is red when the path of the service file changes (the path of the systemd unit and of the package is the same one).
- [ ] f2: a test for each of `web`, `config`, `calibrate`, `level`, `mark`: a closed service file stops the command, also with `--data-dir`.
- [ ] f3: tests for another open error and for the `sudo` step of a closed `--config` file.
- [ ] f6: a wrong path of a copied session says "session not found".
- [ ] f4, f5, f7: README, `docs/INSTALL.md` and `docs/PLAYBOOKS.md` have `sudo` where a command now needs it, and the note about 1.1.1 is exact. CHANGELOG names exit code 2.
- [ ] The place of the service file on Windows is decided before a Windows release.
- [ ] Rest of 0758: the built program runs one time with a service file and one time with a closed one (`verify-linkwatch`).

## How to check

Each test is red with its mutation from the review.
