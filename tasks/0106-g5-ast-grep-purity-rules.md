---
id: 0106
title: G5: ast-grep core purity rules with rule tests
status: todo
priority: p1
size: m
depends: 
branch: 
---

## Why

The pure core (`model`, `classify`, `analyze`, `verdict`, `compare`) must not use a clock, files, tokio or sockets, and must not import services, surfaces, adapters or extensions. Today only review catches this. These rules are a bridge until the workspace split (ADR 0007).

## Done when

- [ ] ast-grep rules ban the clock, `std::fs`, tokio and sockets in the core.
- [ ] ast-grep rules ban imports of services, surfaces, adapters and extensions from the core.
- [ ] Each rule has a test with a failing and a passing example.
- [ ] CI runs the rules and the rule tests.

## How to check

Run the rule tests. Add a banned call to a core file in a scratch branch; the rules fail.
