---
id: 0104
title: G3: hygiene job (unused deps, typos, workflow lint)
status: done
priority: p2
size: s
depends: 
branch: t3/ci-gates-fmt-guard-deny
---

## Why

Unused dependencies, typos and unsafe workflow settings grow without a check.

## Done when

- [x] The unused `thiserror` dependency is removed.
- [x] A CI job runs cargo-machete, typos, zizmor and actionlint.
- [x] The job passes on master.

## How to check

Run each tool locally in Docker or the CI job; all pass.
