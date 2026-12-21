---
id: 0561
title: Wi-Fi card: no stale channel values; BSS Load in the evidence bundle
status: doing
priority: p1
size: s
depends: 0557
branch: t3/task-0561
---

## Why

Review 0557 r1. After a roam the card shows the noise and the busy value of the old channel.

## Done when

- [ ] The card uses `channel_load` only when its frequency equals the link frequency.
- [ ] "not available from this adapter" shows only when no survey of the run gave a noise value, or the text says "not reported".
- [ ] A utilisation above 0 never shows as 0 %.
- [ ] The label of the access point value differs from the label of our own survey value (English and Ukrainian).
- [ ] The demo has a noise value.
- [ ] The evidence bundle keeps `bss_load_stations` and `bss_load_util_255`.

## How to check

UI test rows in `src/web/ui/test/`; a bundle redaction test. Full CI on the CI host.
