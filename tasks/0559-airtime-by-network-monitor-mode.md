---
id: 0559
title: Spec for airtime by network in monitor mode (clean and full mode)
status: dropped
priority: p3
size: m
depends: 0558
branch:
---

## Why

Owner 2026-12-21. We see which networks exist, not which one uses the air. Monitor mode can show it.
It answers one question that no other source answers: who used the air in scenario S1 of [docs/design/feature-interaction.md](../docs/design/feature-interaction.md). Trial only; no code after it without the owner.

## Done when

- [ ] A trial on the lab adapter answers: can it monitor its own channel while it stays connected? If not, a second adapter is needed.
- [ ] `docs/design/airtime-monitor.md` describes two modes, both off by default. Clean: only sums per network (airtime, frames, retry share), no device address. Full: frame header records with device addresses, with a warning at each start that names what is captured.
- [ ] In both modes no frame payload is stored. Full mode data stays local: not in the support pack, the evidence bundle or the guest view.
- [ ] The owner approves the spec before code.

## How to check

Review of the spec. Model: Opus.

## Dropped

Owner yes, 2026-12-23 (docs/design/feature-map.md, section 4). It takes the Wi-Fi adapter away from the measurement (a guess, not tested).
