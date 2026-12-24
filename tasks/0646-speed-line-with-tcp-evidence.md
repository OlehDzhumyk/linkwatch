---
id: 0646
title: "The speed line of the report shows packets out of order and the queue delay"
status: todo
priority: p3
size: s
depends: 0642
branch:
---

## Why

**Not now** ([docs/design/feature-interaction.md](../docs/design/feature-interaction.md), section 8): a person cannot use the number. Start after 20 tests on 2 hosts.
A slow speed test has no evidence today that packets were lost before this host.
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.3, step B2 of section 6.5.

## Done when

- [ ] "40 of 1000 packets came out of order" is in the speed line; a session with no field shows no such text.
- [ ] The two speed findings get it as evidence. No limit for "too many" before 20 tests on 2 hosts.
- [ ] It never changes an attribution.
- [ ] The row of step B2 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; the checks of AGENTS.md "Verifying".
