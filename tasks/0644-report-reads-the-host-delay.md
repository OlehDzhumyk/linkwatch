---
id: 0644
title: "The report uses the delay of this host (`t_host_delay`, `HostDelay`)"
status: todo
priority: p2
size: m
depends: 0641, 0639
branch:
---

## Why

The stored value must clear the network when this device was late.
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.2, step A2 of section 6.5.

## Done when

- [ ] Starts only after 7 days of data from the lab host. The limit is accepted only with 0 `t_host_delay` on a day with no late tick.
- [ ] A router RTT of 60 ms with `host_ms` 45 is explained by the host; with no field the result is as before.
- [ ] It never explains a lost probe and never clears the adapter or the driver.
- [ ] Texts in English and natural Ukrainian on each surface.
- [ ] The row of step A2 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; full CI.
