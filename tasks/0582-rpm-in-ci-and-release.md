---
id: 0582
title: CI and release build and publish the .rpm (owner-only files)
status: done
priority: p3
size: xs
depends: 0406
branch: t3/task-0582
---

## Why

0406 added the `.rpm` build. CI and release wiring needs edits of owner-only files. The owner allowed the change of `release.yml` on 2026-12-22. `ci.yml` got its part in 0602.

## Done when

- [x] CI builds and checks the x86_64 and aarch64 `.rpm`; the release publishes them with SHA256SUMS.
- [x] `docs/ops/release.md` and `docs/INSTALL.md` say it.
- [x] One run on a real rpm host, or the task says why not. Why not: 0406, 0597 and this task had only containers. The container test is in 0597 (`fedora:latest` with systemd as PID 1, aarch64: install, upgrade, removal, install again; 0406 also used `rockylinux:9`). Not covered: x86_64 install, SELinux in enforcing mode, `firewalld`, a real boot. The real host is a box of task 0601.

## How to check

A release dry run.

## Result (2026-12-22)

CI builds and checks both `.rpm` files since 0602; its GitHub run is green (0611). The shell steps of the job `release`, taken from `release.yml`, ran in the CI container on the CI host in a scratch copy, with the real static binaries:

- An old `.rpm` was put into `dist-release` first. The step removed it and made the six packages of 1.1.1; `check-deb.sh` and `check-rpm.sh` passed for both CPU types, and `sha256sum -c` passed for each of the six files.
- `publish-release.sh` with a fake `gh` gave the six packages and `SHA256SUMS.txt` to `gh release create`.
- With an `rpmbuild` that fails, the step stops with exit 1 and makes no `SHA256SUMS.txt`.

Not tried: the job on GitHub itself. The next manual start of `release.yml` (it publishes nothing) or the next release shows it.
