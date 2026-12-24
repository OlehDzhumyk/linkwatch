---
id: 0817
title: "A date and an inline table for the same key name the right line"
status: todo
priority: p3
size: s
depends: 0815
branch:
---

## Why

Round 2 of the review of 0815 (`reviews/2026-12-23-0815-claude-opus-5-6-r2.md`, f1 and f2). Both effects are small: the key and the text are correct.

## Done when

- [ ] `[[interfaces]]`, `name = 2026-01-01`, `[[interfaces]]`, `name = { x = 1 }`: the error does not name line 2. It names line 4 or no line. The reviewer tried this repair: do not use the direct position when the value there is a `DeValue::Datetime`. Cost: some errors with two bad values lose a right line.
- [ ] `[advisor.accept]` and `[targets.internet]`: the text tells the reader that a list is written `accept = [...]`.
- [ ] One table row for each case, red without the change.

## How to check

`cargo test -p lw-config`, then the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-config/src/toml_text.rs`, `crates/lw-config/src/config_error_tests.rs`, `CHANGELOG.md`, `tasks/0817-*.md`
