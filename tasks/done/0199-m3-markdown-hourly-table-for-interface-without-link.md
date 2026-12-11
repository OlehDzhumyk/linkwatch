---
id: 0199
title: M3: Markdown prints an empty hourly table for an interface that never had link
status: done
priority: p3
size: xs
depends: 
branch: t3/w13-analyze-on-base
---

## Why

Live-data test of master (cd54699). The finding says the cable interface "never had link". The
Markdown report still prints `## Hourly profile: <iface>` with the table header and no rows
(`analyze/markdown.rs`, the loop over `r.ifaces`).

Failing input (synthetic): two interfaces, one with `no_link` in every tick. Expected: no hourly
section for it (the finding already tells the reader). Today: header and no rows.

Model: Sonnet. Kind: behaviour change (Markdown only).

## Done when

- [x] An interface with `had_link == false` (or no hour rows) gets no hourly section.
- [x] Test with the two-interface input; fails on the old code.

## How to check

`TARGET_VOLUME=lw-target-0199 scripts/ci.sh --docker` passes.

## Result

The Markdown has an hourly section only for an interface with hour rows. This also covers an
interface whose measured ticks all belong to observer incidents: it has no hour rows.

Golden diff: none. The change is in the Markdown only, and each interface of each fixture has hour
rows.
