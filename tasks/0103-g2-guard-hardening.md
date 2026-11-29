---
id: 0103
title: G2: guard hardening (fail closed, tests, golden/baseline/workflow guard, rustfmt hook)
status: todo
priority: p1
size: m
depends: 
branch: 
---

## Why

The agent guard must stop the mistakes in AGENTS.md. A guard that fails open, or has no tests, does not protect.

## Done when

- [ ] `guard.sh` fails closed: an error in the guard blocks the action.
- [ ] Guard tests run in CI.
- [ ] An Edit or Write guard blocks changes to golden files, `tools/size-baseline.json` and workflows without an explicit flag.
- [ ] A PostToolUse hook runs rustfmt on edited Rust files.

## How to check

Run the guard tests. Try a blocked edit by hand and see it blocked.
