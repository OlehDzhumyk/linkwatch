---
id: 0804
title: "A configuration error names the line, the key and a fixed text"
status: doing
priority: p1
size: s
depends:
branch: t3/config-errors-fixed-texts
---

## Why

The credentials file already has this rule (`toml_error` in `crates/lw-config/src/credentials.rs`). The main configuration prints the text of the parser. One rule for both. The owner permitted this task during the pause (2026-12-23).

## Done when

- [x] An error of the main configuration has the file, the line, the known key and a fixed text. It has no text from the file except a known key.
- [x] The reader still learns what to correct: an unknown key, a missing quote, a wrong type and a value outside its limits have different texts.
- [x] One table test: each kind of error, for each table of the configuration.

## How to check

Full CI on the CI host.

Files you own: `crates/lw-config/src/**`, `CHANGELOG.md`, `tasks/0804-*.md`
