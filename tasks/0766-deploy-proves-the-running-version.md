---
id: 0766
title: "A deploy ends with proof of the version that runs"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Source: audit of CI and tests by the agent-workflows coordinator, 2026-12-23. `scripts/deploy.sh` is planned (`docs/process/coordinator.md`, rule 7) and does not exist; it had no task. After an install nobody proves which program runs: task 0597 has a case where a masked service goes on with the old version.
This task writes the script. It is not a permission to deploy: the owner watches each deploy.

## Done when

- [ ] `scripts/deploy.sh <host> <tag>` follows rule 7: only files of the GitHub release, checked against `SHA256SUMS.txt`, own key, no agent of the owner.
- [ ] After the restart the script asks the running service, not the file on the disk, for its version. Another version, no answer in a named time, or an old process is an error with exit code 1.
- [ ] A build between two releases has the same version number as the release. The script says that the version does not prove the commit, or the program gets its commit in the version text; the report recommends one of them.
- [ ] The new session has ticks before the script says "done".
- [ ] Tests with a stub host: right version, old version still runs, service does not start, no answer. Each prints no address and no secret.
- [ ] The script never runs against a real host in this task.

## How to check

The tests; `sh scripts/check-shell.sh`.

Files you own: new `scripts/deploy.sh`, new `scripts/deploy.test.sh`, `docs/process/coordinator.md`, `docs/process/rules-map.md`, `CHANGELOG.md`, `tasks/0766-*.md`
