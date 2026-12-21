---
id: 0190
title: T1: tools/*.py under basedpyright strict and ruff (wide set), in the gates job and scripts/ci.sh (owner rule, strict modes)
status: dropped
priority: p2
size: m
depends: 0188
branch:
---

## Why

BLOCKED (owner, 2026-12-03): write no types for these tools if `ak` (agent-kit) will replace them. Check first which of the 14 tools `ak` takes over (merge, metrics, guards, ratchets); strict mode applies only to what stays. Do not start before the owner answers.

Owner rule 2026-12-03 (agent-workflows WORKFLOW §15 rule 8, `stacks/strict-modes.md`): strict mode in
every language. linkwatch has 14 Python tools with no type checker and no ruff in CI. This is an
owner exception to the freeze (C12). Run after 0188 (it rewrites the ratchet cores and the test-file helper).

1. Pin the Python version (one place: `pyproject.toml` `requires-python` or `.python-version`; the CI image and `scripts/ci.sh` use it).
2. ruff, rule set `E, F, B, UP, SIM, RUF, ANN, PT, I`; basedpyright in strict mode over `tools/*.py` (config in `pyproject.toml`; pin tool versions).
3. Run both in the gates job (`.github/workflows/`) and in `scripts/ci.sh`. Install in `scripts/install-ci-tools.sh`.
4. Fix what is cheap. Baseline the rest with the existing ratchet (`tools/pattern-ratchet.py` style: a count per rule and file, never grows; exceptions expire). Do not add a second ratchet mechanism.
5. Rejects: `# type: ignore` without an error code and a reason (and `# noqa` without a code). Make the check part of the gate.

Model: Sonnet. Kind: tools and CI. Owner exception to the freeze.

## Done when

- [ ] `ruff check` and `basedpyright` run in CI and fail on a new violation (shown with a known-bad file). The baseline holds the rest; its size is in the task.
- [ ] A bare `# type: ignore` fails the gate (test row). Python version is pinned in one place.
- [ ] Full CI passes. Python tests pass.

## How to check

`TARGET_VOLUME=lw-target-0190 scripts/ci.sh --docker`.
Files you own: `tools/*.py`, `tools/*-baseline.json`, `pyproject.toml`, `scripts/ci.sh`, `scripts/install-ci-tools.sh`, `.github/workflows/*.yml` (the gates job only), `docs/process/rules-map.md`, `tasks/0190-*.md`.

## Dropped

Tooling that ak replaces (owner yes, 2026-12-21).
