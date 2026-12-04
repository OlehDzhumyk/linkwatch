---
id: 0214
title: C1: faster GitHub CI (static builds in their own job, a self-cleaning cargo cache) and an off/on remote CI slot on the owner's machines
status: done
priority: p2
size: m
depends: 0213
branch: t3/ci-cache-remote-slot
---

## Why

Owner brief 2026-12-03 (`_ops/ci-briefs/ci-linkwatch.md`, rules in `machines.md`, survey in
`_ops/ci-fox-lab-plan.md`; outside this repo, read them there). GitHub CI median 402 s; the `test`
job is 400 s, of which the static musl builds are 237-305 s, and there is no cargo cache. The queue
is 2 s, so self-hosted runners cut no queue. The local merge CI on the loaded Mac is the real wait.

1. `.github/workflows/ci.yml`: move "Static builds and Debian packages" to its own parallel job
   `static`. Add a cargo cache to `test` and `static`, with every action pinned to a full SHA.
   Cache rules (owner): key on the toolchain file and `Cargo.lock`, not on the SHA alone; registry
   and target kept apart; save only from `master`; bounded size: a cleanup step before the save
   (for example remove the workspace's own crate artefacts) and a scheduled or count-based purge of
   stale caches. `release.yml` does not change.
2. Device slot (plan option B, not self-hosted runners: the repo is public and must not run fork
   PRs on a self-hosted runner). Write in `docs/ops/ci-slot.md` plus scripts under `ops/ci-slot/`:
   how `scripts/ci.sh --docker` runs on fox-lab, sugarlap or lab over ssh in a container under a
   separate user, one heavy Rust job per machine (a slot lock shared with agent-kit), the container
   reaches the internet but not the LAN, nothing on lab's isolated CPUs 2 and 4 (cpuset), and one
   script that turns everything off and back on, leaving the machine as it was. No change to kernel,
   boot, governor, C-states, IRQ, sysctl or packages. Steps that need sudo, a token or a secret are
   written for the owner; the agent runs nothing on those machines.

Model: Sonnet. Kind: CI and ops (owner exception to the tooling pause). Start after 0213 merges:
it changes `.github/workflows/ci.yml` too.

## Done when

- [x] The workflow change passes `actionlint` and `zizmor`; after the merge, two consecutive runs on `master` show the new times and a cache hit on the second (the coordinator checks this). Checked: runs on 95da06e and de12c3a took 234 s and 242 s without a cache (the save came after they started); e025015 restored all four caches ("Cache restored from key" for registry and target in `test` and `static`), test job 164 s, static job 144 s.
- [x] Device slot: dropped by the coordinator, 2026-12-03. The owner chose the CI of agent-kit on the owner devices (rootless Podman, LAN closed). A later linkwatch task adds `ci/Containerfile` and `ci/remote.conf` for it. The slot scripts stay in the branch history (ff05082).
- [x] The report gives before/after run time (expected 402 s -> 250-300 s), cache size and hit rate, and the owner actions. Before: median 402 s. After: 234-295 s cold, jobs 144-164 s warm. Caches: registry 21 MiB, test target 418 MiB, static target 238 MiB. Hit: every run after the first save. Owner actions: none (the device slot was dropped; task 0248).

## State (worker, 2026-12-03)

- Workflow: actionlint and zizmor pass (Docker, pinned versions). The two `master` runs after
  the merge are still to check (coordinator): times, "Cache restored", `gh cache list` sizes.
- Expected: cold run 250-310 s (static builds, then a save); warm run about 150-200 s.
  Cache bound: three caches at most (registry, test target, static target), caps 1 GiB and
  3 GiB before compression; `docs/ops/ci-cache.md`.
- Slot: written, not installed, then removed (see Done when). The scripts ran on the
  Mac against Docker Desktop (off refuses, probe fails closed on an open LAN target and on a
  forbidden CPU, full checks in the slot container); never on an owner machine.

## How to check

`TARGET_VOLUME=lw-target-0214 scripts/ci.sh --docker`; `gh run list` after the merge.
Files you own: `.github/workflows/ci.yml`, `docs/ops/**`, `ops/**`, `CHANGELOG.md`, `tasks/0214-*.md`.
