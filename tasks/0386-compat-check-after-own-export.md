---
id: 0386
title: The API compat check reads the bindings after its own export (no re-read loop)
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Architecture review 12 f5. `crates/lw-web/src/api/compat_tests.rs` `read_whole` (`:16`, `:233-242`)
re-reads a binding up to 100 000 times with `yield_now`, because parallel ts-rs export tests rewrite
the same files. A workaround for a race; a slow host can still give a false failure.

Kind: test refactor. Model: Sonnet.

## Done when

- [ ] The compat check runs after its own export (one serial test) or checks the export in memory.
- [ ] The re-read loop is deleted; the check still fails when a binding drops a field (mutation in Result).

## How to check

Full CI on the CI host.
- Review 0386 r1 Opus f1 (nit PLAUSIBLE): the compat check is behind `cfg(feature = "ts")`; if the root
  dev-dependency `lw-web = { features = ["ts"] }` (Cargo.toml:142) goes, the check is skipped silently.
  A CI step could assert that `api_fields_change_only_by_adding` is in the test list.
