---
id: 0854
title: "The home setup names the missing permission when the platform hides the router MAC"
status: todo
priority: p2
size: s
depends: 0668, 0700
branch:
---

## Why

Finding f5 of `reviews/2026-12-22-0648-claude-opus-5-6-r1.md`, split from 0700 (coordinator, 2026-12-25): a new `HomeBlocker` value changes `testdata/compat/api-fields.txt` and the bindings, which 0668 changes at the same time. It must be closed before the macOS router and Wi-Fi readers give data.

## Done when

- [ ] When the platform hides the router MAC (`HIDDEN_MAC`), the home setup has its own reason. It names the missing permission and does not say "try again".
- [ ] When the MAC is only not known yet, the text of today stays.
- [ ] The reason reaches the API text, the bindings and both UI languages.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-core/src/home_network/**`, `crates/lw-web/src/api/home.rs`, `crates/lw-web/src/home_tests.rs`, `testdata/compat/api-fields.txt`, `src/web/ui/src/**`, `src/web/ui/test/home.mjs`, `src/web/ui/dist/**`, `CHANGELOG.md`, `tasks/0854-*.md`
