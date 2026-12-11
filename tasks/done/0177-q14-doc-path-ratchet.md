---
id: 0177
title: Q14: ratchet for repo paths named in docs that do not exist
status: done
priority: p2
size: s
depends:
branch: t3/doc-paths-ratchet
---

## Why

Class "a doc names a path or rule that a move or a delete removed" (task 0158 correct pass,
2026-12-02). Seen 4 times:
- task 0155 item 5: `docs/CONTRACTS.md:4` listed `src/config.rs` (now `crates/lw-config/`);
- task 0156 item 3: `docs/adr/0008-deterministic-gates.md` described ast-grep rules that W3 removed;
- HANDOFF "W4 leftovers" (fixed in commit 92de979): old paths in `docs/FEATURES.md` and the ADR 0007 progress line;
- task 0164 item 2: `docs/CONTRACTS.md` and ADR 0008 listed a deleted rule.

Highest level: a gate with a fix message. No type or test sees a path in prose. A ratchet
fits the repo style: a baseline of today's misses that may only shrink, a message that names the
fix. `tools/check-rule-globs.py` is the same kind of gate for rule files. Owner, 2026-12-02: checks born from review may start now (the freeze holds for other mechanisms).
Model: Sonnet. Kind: tooling.

## Done when

- [x] `tools/check-doc-paths.py` (standard library only): every backticked token in
      `AGENTS.md`, `docs/*.md` and `docs/process/*.md` that starts with `src/`, `crates/`,
      `tools/`, `scripts/`, `docs/`, `.claude/` or `.github/` and has no `<`, `*` or space must exist.
      ADRs and task files are history and are skipped.
- [x] A miss prints file, line, the token and the fix: "update the path, or delete the line".
- [x] A baseline file holds today's misses; the check fails only on a new one. A miss that is
      deliberate (`scripts/deploy.sh` in `docs/process/rules-map.md`, a file that does not exist yet)
      uses an inline exception with a reason and a date, as the pattern ratchet does.
- [x] Self-test with a table: existing path passes, missing path fails with the fix text, a
      glob and a placeholder are skipped, a baselined miss passes.
- [x] CI job `gates` and `scripts/ci.sh` run it. `Baseline-change:` trailer on the first
      baseline (add the file to `tools/check-trailers.py` if the repo rule needs it).
- [x] Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0177 scripts/ci.sh --docker` passes.
Files you own: `tools/check-doc-paths.py`, `tools/test_check_doc_paths.py`,
`tools/doc-paths-baseline.json`, `tools/check-trailers.py`, `tools/test_check_trailers.py`,
`scripts/ci.sh`, `.github/workflows/ci.yml`, `CHANGELOG.md`, `tasks/done/0177-*.md`.
