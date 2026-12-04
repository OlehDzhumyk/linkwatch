---
id: 0248
title: C2: linkwatch CI on the owner devices (ci/Containerfile and ci/remote.conf for the agent-kit device CI)
status: done
priority: p2
size: s
depends:
branch: t3/task-0248-device-ci
---

## Why

Owner request through the agent-kit coordinator, 2026-12-04. The device CI of agent-kit (task 0121
there, merged) runs any repository's CI in rootless Podman on the owner's hosts: LAN closed, one
heavy job per host, `CI_HOST=auto` takes the first free host. It replaces the device slot that 0214
dropped. Read the agent-kit doc on device CI (sections 1, 2, 3 "The Containerfile of a project"
and "Owner steps for another project"). Agent-kit's own full CI took 131-167 s there.

1. `ci/Containerfile`: a Rust image with what `scripts/ci.sh` needs: the toolchain of the
   `deskd-dev-check` image (stable, clippy, rustfmt), Node for the UI check, python3, git, and the
   hygiene tools of `scripts/install-ci-tools.sh` (cargo-machete, typos, actionlint, zizmor,
   cargo-deny, cargo-nextest), installed at build time. A user with uid and gid 1000; the
   directories `/work/src`, `/work/src/target`, `/usr/local/cargo/registry` and the uv cache
   in the user's home (exact path in the agent-kit doc) owned by it. Name the files the image needs in the `# ak-ci-files:` line.
   RUN steps run on each host's default network: keep them to package and tool installs.
2. The container has no container engine and no git history: `ci/remote.conf` runs the checks
   directly (`command=sh scripts/ci.sh`, `timeout=1500`; plain words only, no quotes, `;` or `=`).
   The commit trailers and `ak tasks check` stay on the host before the run: set
   `CI_TRAILERS_ON_HOST=1` and `CI_TASKS_ON_HOST=1` with `ENV` in the Containerfile (`ak` is not
   in the image), and `CARGO_TARGET_DIR=/work/src/target`.
3. The owner (or the agent-kit coordinator) runs from the agent-kit checkout:
   `sh scripts/ci-devices.sh on --repo <linkwatch checkout>`, then `sh scripts/ci-devices.sh check-net`,
   then `CI_HOST=auto sh scripts/ci-remote.sh --repo <linkwatch checkout>`; compare with a local
   `scripts/ci.sh --docker` run (time, test counts, skipped gates).
4. After one green device run: `merge.sh` uses the device CI when `CI_HOST` is set; red never falls
   back to local (as agent-kit's merge skill does). A separate commit, after the owner's yes.

No host name, account name or machine fact in this repository (they stay in the local hosts file of
agent-kit).

Model: Sonnet. Kind: CI (owner exception to the tooling pause).

## Done when

- [x] `ci/Containerfile` and `ci/remote.conf` committed; the image builds and `sh scripts/ci.sh --in-place` passes inside it with no skipped gate (the image was built on the three hosts with `ci-devices.sh on`, not with local Docker).
- [x] One green device run (owner step) with time and test counts in the report; then item 4. Owner asked on 2026-12-04 to use all machines; the coordinator ran `on --repo`, `check-net` (ok on all three hosts) and `CI_HOST=auto ci-remote.sh`: GREEN on 44fef8f in 97 s (cold target volume), 689 tests passed, 12 skipped, both test runs, `ci: all checks passed`. Local Docker CI takes about 5 min. Item 4 is in the same branch (`merge.sh` with `CI_HOST` and `AK_CI_REMOTE`; `scripts/ci.sh --host-checks`).

## How to check

`docker build -f ci/Containerfile` then the command of `ci/remote.conf` in that image; `TARGET_VOLUME=lw-target-0248 scripts/ci.sh --docker`.
Files you own: `ci/**`, `scripts/ci.sh`, `.claude/skills/merge-agent/**` (item 4 only), `docs/ops/**`, `tasks/0248-*.md`.

