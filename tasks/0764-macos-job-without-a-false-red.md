---
id: 0764
title: "A missing macOS runner does not make `master` red"
status: done
priority: p1
size: s
depends:
branch: t3/task-0764
---

## Why

Source: audit of CI and tests by the agent-workflows coordinator, 2026-12-23. The owner permitted this change of `.github/workflows` on 2026-12-23.
Checked on GitHub on 2026-12-23: of the last 58 finished `ci` runs on `master`, 9 are red. In each of the 9 the only job without success is `native (macos-26)`: `cancelled` after 15 minutes, 0 steps. No runner took it.
A real failure is hard to see between them. `packaging/publish-release.sh` needs a green `ci` run on the commit, so a release can also stop for this reason.
Why GitHub gave no runner is not known. Several pushes in a few minutes came before most of them.

## Done when

- [x] Recommended way: the macOS job runs at night and on a manual start, not for each push. The check of 0612 stays (all features compile on macOS). The Windows job stays for each push.
- [x] The release still needs one green macOS run on the same commit. `publish-release.sh` checks it and names the missing run. A `cancelled` or missing run is not green. Rows in `publish-release.test.sh`, red without the change.
- [x] The night run checks the newest commit of `master`. A real compile error there is red, and the text of the job says how to start it by hand.
- [x] `docs/ops/release.md` has the step "start the macOS run and wait" before the tag.
- [x] Rejected: `continue-on-error` alone. It hides a real error too.

Coordinator, 2026-12-24: the run by hand on `master` is green (GitHub run 51617906295). A probe branch with a macOS compile error is red and its text names a fault of the code (51620598037). One run without a runner is red and says "nothing about the code" (51617978046). Open: the first night run on the newest commit (box in 0831).

## How to check

One manual run with a runner is green. One branch with a macOS compile error is red. `sh packaging/publish-release.test.sh`.

Files you own: `.github/workflows/**`, `packaging/publish-release.sh`, `packaging/publish-release.test.sh`, `docs/ops/release.md`, `CHANGELOG.md`, `tasks/0764-*.md`

Coordinator, 2026-12-25: the first night run was green on 6fd8d3f3, the newest pushed commit at that time.
