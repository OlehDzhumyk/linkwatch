---
id: 0645
title: "Finding: large packets get lost behind the router without a message"
status: todo
priority: p3
size: s
depends: 0643
branch:
---

## Why

A person sees pages or a VPN stop while the ping is good.
"All monitored paths are healthy" contradicts this finding, so it takes the first sentence, as `degraded` does ([docs/design/feature-interaction.md](../docs/design/feature-interaction.md), S10).
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.4, step C2 of section 6.5.

## Done when

- [ ] `f_pmtu_silent` needs all five conditions of section 6.4.
- [ ] One target only, or a "too big" message, gives no finding.
- [ ] With no outage the headline is `large_packets`: "No outages, but large packets get lost behind the router. Some pages or VPN connections can stop."
- [ ] It is no verdict and no attribution. Texts in English and natural Ukrainian.
- [ ] The row of step C2 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; the checks of AGENTS.md "Verifying".
