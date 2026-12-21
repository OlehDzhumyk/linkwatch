---
id: 0166
title: D3: key Report::incidents by Verdict (delete ALL, incidents_of, cause_key)
status: dropped
priority: p3
size: m
depends: 
branch:
---

## Why

DEFERRED to 1.0 (coordinator for the owner, 2026-12-03). Stays blocked.

Opus review 2026-12-02, subtraction, PLAUSIBLE. `crates/lw-model/src/model/verdict.rs:8`
(`Verdict::ALL`), `crates/lw-support-report/src/incident_rows.rs:107-115` (`incidents_of`),
`stages/incidents.rs:28` (`cause_key`): serde writes unit-variant map keys as the same snake_case
strings if `Report::incidents` becomes `BTreeMap<Verdict, u32>`. No compiler check keeps `ALL`
complete: a new variant still compiles. This changes a report type, so the plan-depth rule applies:
a spec first and the owner's yes (HANDOFF "Needs owner"). Status `blocked` until then.
Model: Sonnet after the spec. Kind: refactor if the JSON is byte-identical (proof: golden files
unchanged), else behaviour change.

## Done when

- [ ] Spec in the task file: the type, the JSON before and after (identical), the ts-rs binding diff.
- [ ] The owner said yes. The three items are deleted; no golden change; bindings committed. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0166 scripts/ci.sh --docker` passes.

## Dropped

Code change with no user effect (owner yes, 2026-12-21).
