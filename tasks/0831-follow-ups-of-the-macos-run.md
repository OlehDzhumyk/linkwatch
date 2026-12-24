---
id: 0831
title: "The macOS night run: who reads a red run, the commit of a start by hand, stale texts"
status: todo
priority: p2
size: s
depends: 0764
branch:
---

## Why

Review of 0764 (`reviews/2026-12-24-0764-*`, f1 to f5). None of them lets `release.yml` publish without the check.

## Done when

- [ ] f1: `packaging/publish-release.sh`, started by hand, checks the runs of the commit of the tag, not of HEAD. This is for the `ci` run and for the macOS run. A row in `publish-release.test.sh` with HEAD on another commit, red without the change.
- [ ] f2: `docs/ops/release.md` says who reads a red night run and when. `ak` does not show it. Until the release only this run finds a macOS error in `lw-tls`, `cve` and `alerts`.
- [ ] f3: these texts say that the macOS check is in `macos.yml`: `docs/design/platform-seam.md` section 6, `scripts/check-portable.sh`, `docs/design/installation.md`, `docs/RELEASE-1.0.md` (2 places). The comments in `scripts/ci.sh` and `release.yml` need the owner's yes: name them in the report, do not change them.
- [ ] f4, f5: the comment of the gate says that the runner image can change between two runs, and why the rule is still safe. The release step names `gh workflow enable macos.yml`.
- [ ] Coordinator, moved from 0764 (boxes 1 and 3): one green run by hand, one red run on a probe branch with a macOS compile error, and the first night run on the newest commit. Commands: the report of 0764. Then tick the boxes of 0764.

## How to check

`sh packaging/publish-release.test.sh`; full CI on the CI host.

Files you own: `packaging/publish-release.sh`, `packaging/publish-release.test.sh`, `docs/ops/release.md`, `docs/design/platform-seam.md`, `docs/design/installation.md`, `docs/RELEASE-1.0.md`, `scripts/check-portable.sh`, `CHANGELOG.md`, `tasks/0831-*.md`
