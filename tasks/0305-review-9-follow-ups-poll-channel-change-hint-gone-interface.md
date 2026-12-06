---
id: 0305
title: Review 9 follow-ups: poll channel change hint, gone-interface alert window, adapter reset text
status: in-progress
priority: p1
size: s
depends:
branch:
---

## Why

Opus re-check of branch 0286 (round 2). No must; three should items left.

- S-A `crates/lw-core/src/analyze/stages/facts.rs:122`: a poll-only ChannelChange (same BSSID, listener down)
  is no AP evidence now, and gives no hint either. Keep `ev_near` with `not_before: None` for `ap_side` and
  unblinding; add a `channel_switch_hint` fact from `span_near`, used only for the hint
  (`network.rs:88`). Case: DFS switch 5500 to 5180 MHz, episode 100-108 s, poll at 110 s, listener down.
- S-B `crates/lw-sense/src/link.rs:225-227` and `candidates.rs:79`: the "interface gone" alert has an exact
  time but still gets the 5 s window. A user pulls a USB dongle at 103 s during a real AP outage from 100 s:
  `ObserverConfirmed`, the real fault leaves the network totals. Give `HostAlert` a typed origin (gone or
  index change); a "gone" alert is a cause only when its offset is at most one tick; index changes keep 5 s.
- S-C `candidates.rs:132`: text "The Wi-Fi driver reset at the start of the outage." shows also for a pulled
  USB adapter or a wired adapter. Make it role-neutral; update `locale_en.ts` and `locale_uk.ts`.
- Check: does `crates/lw-sense/src/host.rs:414-426` still send `DriverReset` from the 30 s host poll? If so
  the log shows two resets; remove the second.
- Also from task 0286 `## Follow-ups`: S3 (MLO connect without ATTR_MAC).

Model: Opus (observer blame). Kind: behaviour change.

## Done when

- [ ] A table row per item that fails before the fix.
- [ ] Owned files: crates/lw-core/src/analyze/stages/**, crates/lw-core/src/analyze/attribution/**, crates/lw-sense/src/link.rs, crates/lw-sense/src/host.rs, crates/lw-sense/src/wifi/**, crates/lw-model/src/**, src/web/ui/src/locale_en.ts, src/web/ui/src/locale_uk.ts, docs/FAILURE-SCENARIOS.md, docs/HOST-ISOLATION-SCENARIOS.md, CHANGELOG.md, tasks/0305-*.md

## How to check

`TARGET_VOLUME=lw-target-0305 scripts/ci.sh --docker`.
