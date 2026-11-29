---
id: 0104
title: G3: hygiene job (unused deps, typos, workflow lint)
status: todo
priority: p2
size: s
depends: 
branch: 
---

## Why

Unused dependencies, typos and unsafe workflow settings grow without a check.

## Done when

- [ ] The unused `thiserror` dependency is removed.
- [ ] A CI job runs cargo-machete, typos, zizmor and actionlint.
- [ ] The job passes on master.

## How to check

Run each tool locally in Docker or the CI job; all pass.
