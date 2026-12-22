---
id: 0645
title: "Finding: large packets get lost behind the router without a message"
status: todo
priority: p2
size: s
depends: 0643
branch:
---

## Why

A person sees pages or a VPN stop while the ping is good.
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.4, step C2 of section 6.5.

## Done when

- [ ] `f_pmtu_silent` needs all five conditions of section 6.4.
- [ ] One target only, or a "too big" message, gives no finding.
- [ ] It is no verdict and no attribution. Texts in English and natural Ukrainian.
- [ ] The row of step C2 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; full CI.
