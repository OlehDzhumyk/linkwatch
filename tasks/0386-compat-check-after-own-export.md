---
id: 0386
title: The API compat check reads the bindings after its own export (no re-read loop)
status: done
priority: p3
size: s
depends:
branch: t3/w13-tests-on-base
---

## Why

Architecture review 12 f5. `crates/lw-web/src/api/compat_tests.rs` `read_whole` (`:16`, `:233-242`)
re-reads a binding up to 100 000 times with `yield_now`, because parallel ts-rs export tests rewrite
the same files. A workaround for a race; a slow host can still give a false failure.

Kind: test refactor. Model: Sonnet.

## Done when

- [x] The compat check runs after its own export (one serial test) or checks the export in memory.
- [x] The re-read loop is deleted; the check still fails when a binding drops a field (mutation in Result).

## How to check

Full CI on the CI host.

## Result

The check writes the bindings into its own folder (`export_api_types`, the same list as
`ts_bindings`). It needs the feature `ts`, which the root package turns on for `cargo test`.
Mutations in `crates/lw-web/src/api/limits.rs`, run on the CI host:

- `#[serde(skip)]` on `Limits.drops_bad_per_h`: `api_fields_change_only_by_adding ... FAILED`,
  `Gone ... [ "Limits.drops_bad_per_h" ]`, `New ... []`.
- `#[serde(rename = "drops_poor_per_h")]` on it: `FAILED`, `Gone ... [ "Limits.drops_bad_per_h" ]`,
  `New ... [ "Limits.drops_poor_per_h" ]`.

## Follow-ups
- Review 0386 r1 Opus f1 (nit PLAUSIBLE): the compat check is behind `cfg(feature = "ts")`; if the root
  dev-dependency `lw-web = { features = ["ts"] }` (Cargo.toml:142) goes, the check is skipped silently.
  A CI step could assert that `api_fields_change_only_by_adding` is in the test list.
