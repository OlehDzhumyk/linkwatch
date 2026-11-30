---
id: 0126
title: L1: unseen ISP hop gives line_problem; honest verdict for upstream of router
status: done
priority: p1
size: m
depends: 0125
branch: t3/unseen-isp-hop-verdict
---

## Why

An unseen ISP hop can give `line_problem` without proof. The honest verdict is: upstream of the router, line or internet unknown.

## Done when

- [x] Verdict and headline say "upstream of router, line vs internet unknown" when the ISP hop is unseen.
- [x] Golden diff explained entry by entry.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).
