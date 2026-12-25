---
id: 0644
title: "The report uses the delay of this host (`t_host_delay`)"
status: blocked
priority: p3
size: m
depends: 0641, 0639, 0755, 0701
branch:
---

## Why

Blocked, 2026-12-25: it waits for the recording 0755.

The stored value must clear the network when this device was late.
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.2, step A2 of section 6.5.
Change from [docs/design/feature-interaction.md](../docs/design/feature-interaction.md) (S16, X4): `HostDelay` is no suspect of the attribution. A slow tick is no
outage, so this suspect could never act. The value belongs to the very late answers (stalls), the degraded time and the delay lines.

## Done when

- [ ] Starts only after 7 days of data from the lab host. The limit is accepted only with 0 `t_host_delay` on a day with no late tick.
- [ ] A router RTT of 60 ms with `host_ms` 45 is no stall and no degraded tick of the network. With no field the result is as before.
- [ ] A late tick counts only as a late tick: `t_host_delay` counts ticks on time. One event never gives two trust reasons.
- [ ] No change in `analyze/attribution/**`.
- [ ] It never explains a lost probe and never clears the adapter or the driver.
- [ ] Texts in English and natural Ukrainian on each surface.
- [ ] The row of step A2 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; the checks of AGENTS.md "Verifying".
