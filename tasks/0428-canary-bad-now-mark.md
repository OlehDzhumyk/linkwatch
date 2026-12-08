---
id: 0428
title: Bad-now mark (web UI, CLI, API) makes a note event and an evidence bundle
status: todo
priority: p1
size: s
depends: 0427
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 step 6, gap G4.
A canary user notices a bad moment ("the call froze now"). Today there is no way to mark it, so
the moment is lost in the data. Model: Sonnet. Kind: feature.

## Done when

- [ ] A "bad now" button in the Now view, `POST /api/mark` (token needed), and `linkwatch mark [--note TEXT]`.
- [ ] The mark writes a note event (text length limited, stored as given, never in the pack unless `admin`) and asks for an evidence bundle around that time (0427).
- [ ] The report lists marks next to incidents; a mark with no bad tick says so ("linkwatch saw no fault at this time"), EN and UK.
- [ ] Owned files: crates/lw-web/src/**, src/web/ui/**, src/cli/**, crates/lw-run/src/**, crates/lw-core/src/**, CHANGELOG.md, tasks/0428-*.md

## How to check

Full CI; UI check and build (commit dist).
