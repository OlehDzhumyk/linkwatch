---
id: 0853
title: "Tests and texts: each command reads the service file"
status: done
priority: p2
size: s
depends: 0758
branch: t3/task-0853
---

## Why

Review of 0758, round 1 (`reviews/*-0758-*-r1.md`, f1 to f7). The code is right, but a wrong path of the service file passes all tests and brings the defect of 0758 back.

## Done when

- [x] f1: a test is red when the path of the service file changes (the path of the systemd unit and of the package is the same one).
- [x] f2: a test for each of `web`, `config`, `calibrate`, `level`, `mark`: a closed service file stops the command, also with `--data-dir`.
- [x] f3: tests for another open error and for the `sudo` step of a closed `--config` file.
- [x] f6: a wrong path of a copied session says "session not found".
- [x] f4, f5, f7: README, `docs/INSTALL.md` and `docs/PLAYBOOKS.md` have `sudo` where a command now needs it, and the note about 1.1.1 is exact. CHANGELOG names exit code 2.

Moved on 2026-12-25: the place of the service file on Windows to 0680, the run of the built program to 0790.

## How to check

Each test is red with its mutation from the review.

## Follow-ups

- The UI text `pb.p9.start` (`src/web/ui/src/locale_en.ts`, `locale_uk.ts`) says `linkwatch check --deep.` without `sudo`; `docs/PLAYBOOKS.md` P9 now has `sudo -u linkwatch` (as root the check hides `icmp permission` and `data dir` faults).
- A wrong relative path needs the data folder (`lw_session::access`), so for a user without rights it is still an error of the rights: `copies/x` names the service file, `../x` can say "permission denied" when the data folder is closed.
