---
id: 0765
title: "The packaged binary runs once before it is published"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Source: audit of CI and tests by the agent-workflows coordinator, 2026-12-23. The owner permitted this change of `.github/workflows` on 2026-12-23. Starts after the pause.
The release job tests a glibc build (`cargo test --release`). Then another job builds the static musl binaries, and these are published. `check-deb.sh` and `check-rpm.sh` read the packages and never start the program.
Task 0597 ran one musl binary by hand, only on aarch64 and only once.

## Done when

- [ ] The binary is taken out of each finished package (`.deb`, `.rpm`, `.tar.gz`), not from `target/`.
- [ ] `linkwatch --version` gives exactly the version of the tag.
- [ ] One real command: `linkwatch analyze` on a synthetic golden session gives the expected headline. It needs no network and no right.
- [ ] amd64 and arm64 both run. arm64: a native arm64 runner or `qemu-user`; the report says which one and why. An architecture that did not run is a failure, never "skipped".
- [ ] The step is before the publication and also in `ci.yml`, in one script, so that an error is seen before a tag.
- [ ] Test of the script: a binary of another version, a file that is not a program, and a wrong headline are each red.

## How to check

A manual start of the release workflow (it publishes nothing) shows the step for both architectures.

Files you own: `.github/workflows/**`, new `packaging/smoke.sh`, new `packaging/smoke.test.sh`, `docs/ops/release.md`, `CHANGELOG.md`, `tasks/0765-*.md`
