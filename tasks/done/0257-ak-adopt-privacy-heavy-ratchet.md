---
id: 0257
title: ak adoption: ak privacy, ak heavy and ak ratchet replace the old scripts
status: done
priority: p2
size: s
depends:
branch: t3/ak-adopt-rest
---

## Why

The owner asked to adopt the remaining agent-kit commands (2026-12-04). One implementation of each
check, kept by agent-kit, in place of three local scripts.

## Done when

- [x] `ak privacy` replaces `tools/privacy-check.sh` in `scripts/ci.sh` (host checks), `scripts/verify-fast.sh`
  and the pre-commit hook (`tools/install-hooks.sh`, `ak privacy --staged`). The generic patterns
  moved to `.git/info/privacy-patterns` (ak has no allow list: character classes leave out the
  placeholders). Checked on a scratch repository: real paths and an e-mail hit, the placeholders do not.
- [x] `ak heavy run` replaces the `CI_SLOTS` slot loop of `scripts/ci.sh --docker`.
- [x] `ak ratchet` replaces `tools/pattern-ratchet.py`: rules in `.agent-kit.toml`, baseline
  `ratchet-baseline.toml`. Counts equal the old baseline, plus one indented `#[cfg(test)]` helper
  that the old script did not see. Not kept: the `use` import form (`sleep(d)` after
  `use std::thread::sleep`) and the blanking of comments and strings.
- [x] Old scripts, their tests and `tools/pattern-baseline.json` deleted; `check-trailers.py` no
  longer judges that file (ak keeps the reason of each raise in its baseline).
- [x] GitHub CI: the privacy and pattern ratchet steps are removed (no `ak` there; gitleaks stays).

## How to check

`sh scripts/ci.sh --host-checks` passes; `sh scripts/verify-fast.sh` passes; the device CI is green.


Files you own: `.agent-kit.toml`, `ratchet-baseline.toml`, `scripts/ci.sh`, `scripts/verify-fast.sh`, `.github/workflows/ci.yml`, `tools/*`, `.claude/agents/privacy-auditor.md`, `docs/process/*`, `docs/adr/0008-deterministic-gates.md`, `CHANGELOG.md`, `tasks/done/0257-*`.
