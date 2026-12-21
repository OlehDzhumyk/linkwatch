---
id: 0180
title: L20: IspHopChanged as a typed event, not a free-text note prefix (review 2)
status: dropped
priority: p3
size: m
depends: 0179
branch:
---

## Why

DEFERRED to 1.0 (coordinator for the owner, 2026-12-03). Stays blocked.

Opus review 2026-12-02, Should fix, PLAUSIBLE. `crates/lw-core/src/analyze/hop.rs:83,91` reads
the hop change from the text prefix `"isp hop "` of an `EventKind::Note`: the class "keyed by
strings" again (task 0158 class list). A typed `IspHopChanged { hop, prev }` event removes the
text parse. It changes the stored event format, so the plan-depth rule applies: a spec first and
the owner's yes (HANDOFF "Needs owner"). Status `blocked` until then. Model: Opus for the spec.

## Done when

- [ ] Spec in this file: the event type, the JSON of old recordings (how they still load), the ts-rs binding diff.
- [ ] The owner said yes. Then the change, with golden diff explained. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0180 scripts/ci.sh --docker` passes.

## Dropped

Code change with no user effect (owner yes, 2026-12-21).
