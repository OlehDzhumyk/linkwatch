---
id: 0345
title: "Debt wave: long web UI files (timeline.ts, site.ts, wifi.ts) under 500 lines"
status: done
priority: p1
size: s
depends:
branch: t3/task-0345-on-base
---

## Why

Owner 2026-12-07: debt wave after wave 3. Split from 0341 (Rust). The `file-lines` ratchet lists
`src/web/ui/src/timeline.ts` (852), `site.ts` (736) and `wifi.ts` (614).

## Done when

- [x] Each of the three files is at most 500 lines; `ak ratchet update` removes its entry.
- [x] Pure refactor: the built `dist` behaves the same (same exports used by the pages, same DOM);
      `npm run check && npm run build` pass; `dist` committed; no locale text change.
- [x] One concept per new module; no circular imports.

## How to check

`npm run check && npm run build`, then full CI; no locale or golden file change.

## How to check

`npm run check && npm run build`, then full CI; no locale or golden file change.

## How to check

`npm run check && npm run build`, then full CI; no locale or golden file change.

## Follow-ups
