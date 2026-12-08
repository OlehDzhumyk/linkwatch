---
id: 0394
title: One debounce rule for the classifier, the on-time shadow and the oracle
status: todo
priority: p2
size: s
depends: 0371
branch:
---

## Why

Review 0371 r1 f1 (should CONFIRMED): the debounce rule is in three places: lw-core
`PathClassifier::debounce`/`is_recovery` (`classify.rs:113-156`), `crates/lw-run/src/tick/on_time.rs:32-52`
(`OnTimePath::feed`) and the oracle shadow (`stall_oracle/shadow.rs:42-62`). A later edit of one copy makes
the on-time verdict differ from the shown verdict; then `proof_gate.rs:154` never proves after a stall and
the urgent alert is lost. The sweep cannot see it (its shadow is a copy). Kind: refactor. Model: Opus.

## Done when

- [ ] A pure `Debounce` in lw-core classify, used by `PathClassifier` and `OnTimePath`.
- [ ] The oracle keeps an independent copy on purpose, or uses the same struct and says why the oracle
      stays independent (spec section 7).
- [ ] Sweeps unchanged: small in CI, deep run once (paste the result).

## How to check

`ak check fast`; full CI; deep sweep in local Docker.
