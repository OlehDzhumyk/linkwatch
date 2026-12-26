---
id: 0874
title: "The config is replaced through a private new file, and a key that ended or was not saved gives no access"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Review of the risky paths by a second model family (gemini-4-neon, 2026-12-26), findings 1 to 4. The coordinator read findings 1, 3 and 4 in the code: they are correct.

## Done when

- [ ] F1 (must): `linkwatch level` writes the new config through a file that it creates itself (`create_new`, no link is followed), and that has the final mode from its first byte. Mode and owner stay. A leftover of an earlier stop does not block the command for ever. The other replace functions of `src/cli/**` (drop-in, wizard, tokens) are checked for the same fault; the report names each one.
- [ ] F2: each answer of `/api/` and of the sign-in and pairing pages has `Cache-Control: no-store`, if it does not set its own. Static files stay as they are.
- [ ] F3: a key that ended does not approve a new key, also when the approval was given before its end (`crates/lw-web/src/guests/change.rs`, `put`).
- [ ] F4: a renewal that could not be saved does not count: the end date in memory stays as in the file, and a later save does not store it (`Guests::used`). The owner is not locked out.

## How to check

A test for each finding, red without the change; the checks of AGENTS.md "Verifying".

Files you own: `src/cli/**`, `crates/lw-web/src/access.rs`, `crates/lw-web/src/access/**`, `crates/lw-web/src/guests.rs`, `crates/lw-web/src/guests/**`, `crates/lw-web/src/keys.rs`, `crates/lw-web/src/pairing_routes.rs`, `crates/lw-web/src/*_tests.rs`, `docs/design/access-model.md`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0874-*.md`
