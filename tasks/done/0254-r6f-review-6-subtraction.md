---
id: 0254
title: R6f: review 6 subtraction (UK headline copy, duplicate ak check, stale text)
status: dropped
priority: p2
size: s
depends: 0249
branch:
---

## Why

Opus review 6, subtraction and nits (count 7 with the items in 0250 and 0251).

1. `crates/lw-support-report/src/i18n/headline.rs:58-106`: delete the hand-copied Ukrainian `vc.*`
   sentences; read them through `i18n/catalog.rs` (`uk()`, `fill()`), which already reads `locale_uk.ts`.
   0209 had to change 3 strings in two places. After 0249 (it edits these strings).
2. `scripts/verify-fast.sh:37` repeats the "ak not found" check of `scripts/ci.sh` (`task_files`):
   one copy.
3. `crates/lw-support-report/src/lib.rs:181` and the generated `src/web/ui/src/api/SupportPack.ts:13`
   still say "an ISP hop that was never found".
4. `CHANGELOG.md:71`: an entry that says "No output change" is under `### Fixed`: move it to Internal.
5. `redact/paths.rs:280` writes the `"bearer"` literal again beside the list at line 265.

Model: Sonnet. Kind: refactor (no golden change).

## Done when

- [ ] Each item done or written down with the reason. No golden change. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0254 scripts/ci.sh --docker`.
Files you own: `crates/lw-support-report/src/i18n/**`, `crates/lw-support-report/src/lib.rs`, `crates/lw-support-report/src/redact/paths.rs`, `src/web/ui/src/api/**`, `scripts/verify-fast.sh`, `scripts/ci.sh`, `CHANGELOG.md`, `tasks/0254-*.md`.

## Dropped

Merged into 0295: both delete the UK headline copy. Item 1 and 2 are done (headline.rs is 20 lines; scripts/verify-fast.sh is gone); item 4 is in a released CHANGELOG section. Items 3 and 5 are boxes of 0295.
