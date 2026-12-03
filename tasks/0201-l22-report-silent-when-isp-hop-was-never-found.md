---
id: 0201
title: L22: the report does not say that the ISP hop was never found
status: doing
priority: p3
size: s
depends: 
branch:
---

## Why

Live-data test of master (cd54699). Config `isp_hop_auto = true`, rediscovery every 600 s. In 5
days (7 runs) the hop never answered: every sample has no ISP probe and `summary.json` has
`isp_hop: null`. The classifier is correct (`HopKnown` never knows the hop, so no `isp_down`; the
106 failing internet ticks are `wan_down`; `--reclassify` gives the same report). But the report
does not say it. It prints "0 line/ISP, 0 internet beyond the ISP" in the incident count line.
That reads as "the line was fine". The truth is "line and internet could not be told apart".
Today the session blinds list has only the monitor gap.

Failing input (synthetic): one run, one path, 1000 ticks with `isp: None`, one 5 s `WanDown`
episode. Expected: a session-wide blind or finding "ISP hop not found: the line and the internet
beyond it are not separated". Today: no such text.

Model: Sonnet. Kind: behaviour change; a new message code with EN and UK text (web, Markdown,
pack). Not needed when the session has no `WanDown` tick.

## Done when

- [ ] A blind or finding appears when the hop was never known in any run and a `WanDown` episode exists.
- [ ] The incident count line does not claim "0 line/ISP" without it (or it carries the caveat).
- [ ] Test with the input above; fails on the old code. Golden diff explained per entry.

## How to check

`TARGET_VOLUME=lw-target-0201 scripts/ci.sh --docker` passes.
