---
id: 0194
title: V2: `analyze` (Markdown and JSON) has no headline
status: done
priority: p2
size: s
depends: 
branch:
---

## Why

Live-data test of master (cd54699). `linkwatch analyze` prints findings first, with no headline
sentence, and the JSON report has no verdict or headline field. The web report and the support
pack have one (`verdict::headline`). ARCHITECTURE step R2 says "Web, Markdown and support pack
use it"; the comment in `web/api/report.rs` says an old session gets its own headline "as in the
CLI". The CLI has none. Entry points differ: a person who runs `analyze` does not get the one
sentence that the web shows.

Failing input: any session. `analyze <session>` first line after the period is `## Findings`;
the web `/api/report` has `verdict_summary`.

Model: Sonnet. Kind: behaviour change (Markdown and JSON gain a field and a line; a golden
`snapshot.json` diff is possible: explain each entry).

## Done when

- [x] `analyze::to_markdown` starts with the headline (from `verdict::headline`, no second rule).
- [x] The JSON report has the same headline fields as the web report; ts-rs bindings regenerated if a type changes.
- [x] A test compares the CLI headline with the web headline for one fixture. It fails on the old code.
- [x] CHANGELOG `Unreleased`.

## How to check

`TARGET_VOLUME=lw-target-0194 scripts/ci.sh --docker` passes.
