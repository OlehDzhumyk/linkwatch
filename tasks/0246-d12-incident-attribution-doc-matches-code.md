---
id: 0246
title: D12: docs/INCIDENT-ATTRIBUTION.md matches the code (item 9 of 0218, after 0209)
status: todo
priority: p2
size: xs
depends: 0209
branch:
---

## Why

Item 9 of task 0218 (doc audit 2026-12-03), held back because 0209 changed the same file.
docs/INCIDENT-ATTRIBUTION.md: the header is not a design any more; §3 field names of `IncidentFacts`
(`OwnTicks`, the `*_near` fields); `Inconclusive` in §6 and the mapping table; limits in
`attribution/limits.rs`; M8 done; no `can_judge`; M16 in the session-wide list (per outage since
0208, text with the count since 0209); real E2E ids. Check each claim against the code first.

Model: Sonnet. Kind: docs.

## Done when

- [ ] Each part fixed or written down as not needed, with the reason. `tools/check-doc-paths.py` and full CI pass.

## How to check

`TARGET_VOLUME=lw-target-0246 scripts/ci.sh --docker`.
Files you own: `docs/INCIDENT-ATTRIBUTION.md`, `tasks/0246-*.md`.

