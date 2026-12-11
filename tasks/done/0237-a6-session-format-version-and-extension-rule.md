---
id: 0237
title: A6: a format version in the session meta and one rule for new recorded fields (optional, defaulted, old sessions load)
status: done
priority: p2
size: s
depends: 
branch: t3/task-0237
---

## Why

Architecture note 2026-12-03: new diagnostics (0219-0228) add recorded fields and maybe new streams.
Today old sessions load because of `serde(default)`, but there is no format version and no written
rule. Add `format_version` to the session meta (writer sets it; reader accepts missing as version 1),
and write the rule in docs/CONTRACTS.md: a new field is `Option` or defaulted; a renamed or removed
field needs a version step and a reader for the old form; a new stream is optional for the loader.

Scenarios: (1) a session from 0.13.0 (golden fixture) loads, version 1. (2) a new session writes the
current version. (3) a sample with an unknown extra field still loads (forward tolerance, if the
reader allows it today; write down the choice).

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [x] Meta has the version; old fixtures load unchanged; the rule is in CONTRACTS.md. No golden change except the documented meta field (Golden-change trailer).

## How to check

`TARGET_VOLUME=lw-target-0237 scripts/ci.sh --docker`.
Files you own: `crates/lw-model/src/**`, `crates/lw-store/src/**`, `crates/lw-session/src/**`, `docs/CONTRACTS.md`, `testdata/golden/**`, `CHANGELOG.md`, `tasks/done/0237-*.md`.

## Notes (lead, 2026-12-06)

- The version already existed: `v` in `meta.json` and in every line (`SCHEMA_VERSION`, always 1),
  so no new field and no golden change. Missing `v` never occurred; it stays required.
- Choices written in CONTRACTS.md "Session format": unknown fields load (forward tolerance, as
  before); a line with a newer `v` is skipped and counted apart (`Envelope::from_line`, the one
  reader rule for the full load, the live tail and the hop seed).
- Not here: a frozen v0.13.0 session and a session resumed across an upgrade with pinned
  `expect.json` (task 0308, C3).
