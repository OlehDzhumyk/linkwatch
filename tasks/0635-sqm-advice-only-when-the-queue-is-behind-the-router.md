---
id: 0635
title: "The advice \"turn on SQM\" needs proof that the queue is not in the own Wi-Fi"
status: blocked
priority: p2
size: m
depends:
branch:
---

## Why

Item U1 of [docs/design/upload-test.md](../docs/design/upload-test.md), section 5.4: `f_bufferbloat` compares only the
internet delay during a download. When the own Wi-Fi is the narrow part, the delay to the router rises too, and SQM
in the router does not help. The support ask and the router advice have the same error and another limit.
Blocked: it waits for the owner's yes on D4 of that document (it changes some golden files on purpose).
It is also D5 of [docs/design/feature-interaction.md](../docs/design/feature-interaction.md). It does not need the upload test (0232). Do not run it beside 0637 or 0227: they change `detect.rs` too.

## Done when

- [ ] Rows 8 to 13 of section 5.3 hold for the download; one limit for the finding, the ask and the advice.
- [ ] A Wi-Fi session where the gateway delay rises too gives no SQM ask (red on master).
- [ ] Each changed golden entry is explained.

## How to check

The table test of the rows; full CI; the local-Docker check with the private sessions.
