---
id: 0445
title: web token small follow-ups: listen move from the running service, uk menu text, check fix for owner, owner rule in the spec
status: done
priority: p2
size: s
depends: 0444
branch: t3/w36-0445
---

## Why

Review 0444 r1 (2026-12-08, merge, 2 nits) and the 0444 worker follow-ups.

## Done when

- [x] r1 f1: `web token` decides "the listen moves" from the running service (probe), not from the token file only: a second `--new` before a restart still says "after the restart".
- [x] r1 f2: `src/web/ui/src/locale_uk.ts:255`: "керувати нічим" -> "немає чим керувати"; rebuilt dist.
- [x] `check` with a token file not owned by root gives the fix `chown root:linkwatch`, not `--new`.
- [x] docs/design/web-token.md states the owner rule (uid 0 only).
- [x] Owned files: src/cli/**, src/web/ui/src/**, src/web/ui/dist/**, crates/lw-check/**, docs/design/web-token.md

## How to check

Full CI on the CI host; a red row for f1 first.
