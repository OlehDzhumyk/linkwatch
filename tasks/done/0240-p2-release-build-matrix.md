---
id: 0240
title: P2: before the release: single-feature builds, the minimal binary, musl and Debian builds work after 0213
status: done
priority: p1
size: s
depends: 0214
branch: t3/0240-release-builds
---

## Why

Fable's self-review of 0213: the musl and Debian builds run only on GitHub and were not run after
the crate move; builds with one feature (`cve`, `alerts`, `router-audit` alone) are not checked.
Check them once (Docker locally where possible, GitHub for musl/deb after 0214) and add the
single-feature builds to CI if they are cheap.

Scenarios: (1) `cargo build --no-default-features` builds no TLS and the binary starts. (2) each
single feature builds and its 404 "not built with" stub works. (3) the static musl amd64/arm64 and
`.deb` artefacts build from the new layout.

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [x] Each build passes (log lines shown); the binary without features starts and serves `/api/live`.

## How to check

`TARGET_VOLUME=lw-target-0240 scripts/ci.sh --docker`.
Files you own: `.github/workflows/ci.yml`, `scripts/ci.sh`, `packaging/**`, `Cargo.toml` (features only), `tasks/done/0240-*.md`.

## Result (2026-12-05)

All builds ran in local Docker. No change of `Cargo.toml` or `packaging/**` was necessary.

1. `--no-default-features`: builds with no TLS stack and no SNMP, starts, serves `/api/live`
   (HTTP 200, event stream). The routes of `router-audit` and `cve` answer 404 "not built with".
2. Each single feature builds, starts and passes clippy and the router route test. The routes of
   the other features answer 404. `alerts` has no route: without it, `alerts.enabled = true`
   gives one warning in the log.
3. musl amd64 and arm64 (static), both `.deb` and both `.tar.gz` build with the commands of the
   workflows. Each `.deb` installs on Debian bookworm, serves `/api/live` and purges (amd64
   under emulation; no systemd in the container, so the service unit did not run).
4. CI: two clippy runs for each single feature. `-p linkwatch` without test targets checks what
   the binary build compiles; it fails when `lw-web` does not forward `cve` to `lw-router`. The
   `--all-targets` run checks the test code and cannot see a missing forward. Local time of the
   new steps together: about 30 s with only the dependencies built, 26 s after a change of all
   workspace sources.
   Not seen by any compile check: a forward whose absence still compiles. Example: the root
   `router-audit` without `lw-check/router-audit` builds, and `linkwatch check` loses the check
   of the gateway admin ports. A check of `cargo tree -e features` could see it (not added).

Left for GitHub: the job `static` of `ci.yml` and the job `verify` of `release.yml` on the
GitHub toolchain. Warning: do not start `release.yml` by hand as a test. Its publish step also
runs then, and can replace the files of the released version.
