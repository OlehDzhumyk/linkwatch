---
id: 0858
title: "`linkwatch analyze --lang` gives the Markdown report in Ukrainian"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Owner, 2026-12-22: yes (moved from 0516). The Markdown report of `linkwatch analyze` is English only.

## Done when

- [ ] `linkwatch analyze --lang uk` gives the Markdown in Ukrainian; `en` is the default and gives the text of today, byte for byte. Another value: a clear error and exit code 2.
- [ ] The texts come from the locale keys. No second catalog.
- [ ] `docs/FEATURES.md` and the help text name the flag.

## How to check

A test for each language; the checks of AGENTS.md "Verifying". No golden change.
