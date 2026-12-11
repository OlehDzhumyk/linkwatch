---
id: 0101
title: F3: support-pack redaction gaps, scan caps keep newest, support time offset, UI note
status: done
priority: p0
size: m
depends: 
branch: t3/support-pack-scan-redaction
---

## Why

The support pack is shared outside the owner's control. Some private data is not redacted yet, and scan caps drop the newest data.

## Done when

- [x] Redaction gaps in the support pack are closed, each with a test.
- [x] Scan caps keep the newest data, not the oldest.
- [x] The support pack states its time offset.
- [x] The UI shows a note about the redaction.
- [x] Surfaces named in AGENTS.md are hit or listed as not applicable.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Check that the support pack of a golden fixture has no raw private strings.
