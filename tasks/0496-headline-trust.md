---
id: 0496
title: "Analysis core: suspend limit, power save in the episode window, cross-path share, headline by incidents"
status: done
priority: p1
size: m
depends:
branch: t3/release-arch-review-musts-0496
---

## Why

Release arch review part A (.git/handover/arch-review-A.md): 4 musts give a wrong layer or hide a network outage, and no test fails on them.
Kind: release fix (arch review 2026-12-10). Model: Opus.

## Done when

- [x] f1: a host suspend explains at most `SUSPEND_RECOVER_MAX_S` (named limit, about 30 s, with a reason) of an outage after resume; the rest is network (`host_and_network`). Rows: 20 s stays observer, 1800 s both paths `wan_down` is network.
- [x] f2: `power_save_on` is true only when a power-save reading of that interface in [start - 30 s, end] is on; the M4 share counts one stream per interface. Row: power save on in the first 10 min only, 2 s drops on later days are not observer.
- [x] f3: another path counts as failing too only when its overlap covers a share of the episode (named limit). Row: wlo1 lan_down 600 s, eth0 lan_down 4 s at 300 s -> not RouterProblem.
- [x] f4: the headline tally counts network incidents, not episodes. Row: 3 Wi-Fi-only incidents and 2 router incidents of 2 episodes each -> Wi-Fi.
- [x] f7: the formula test of cross_path.rs is replaced by the f3 row.
- [x] Each golden diff entry is explained in the report.

## How to check

Table rows fail on master; `FULL=1 ak ci remote` GREEN; `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh` (local Docker).
