---
id: 0777
title: "A place name may have Ukrainian letters"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Without a site file, `check_free_point` (`crates/lw-run/src/control.rs`) takes only A-Z, digits and `_ . / -`. "Спальня" is refused. Found by the design of the plan editor (2026-12-23), confirmed in the code. This small repair is useful without the editor.

## Done when

- [ ] Letters of each language are accepted. Control characters, line breaks and invisible direction marks are refused. The limit stays in characters, and a second limit in bytes is a named constant with its reason.
- [ ] The name is safe in each place where it goes: session folder name, `meta.json`, CSV, Markdown, HTML, journal (DEBUG only, task 0542), `strict` pack.
- [ ] The same rule for CLI (`--point`), config and web. The error text names what is not allowed.

## How to check

Each box is a test that is red without the change. The checks of AGENTS.md "Verifying". UI: 390 px and 1440 px, both languages.

Files you own: `crates/lw-run/src/control.rs`, `crates/lw-config/**`, `crates/lw-store/src/session_id.rs`, `CHANGELOG.md`, `tasks/0777-*.md`
