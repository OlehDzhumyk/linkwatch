---
id: 0591
title: Platform seam: CI compiles the whole workspace for macOS and Windows
status: todo
priority: p2
size: xs
depends: 0585, 0590
branch:
---

## Why

After 0590 every crate compiles for both targets. CI must keep it so. Design: section 6 of `docs/design/platform-seam.md`. This task closes 0404. Kind: refactor, no golden change.

## State (task 0611, 2026-12-22)

Done in 0602 and 0611: the first box. The third box is green in the device CI; the first GitHub run of the job `portable` is a box of 0611. The script checks the whole workspace with test code, two times: with named features and with `--no-default-features`. It takes about 30 s per target on the fast CI host, so it needs no cache.
Stays in this task: the two targets in `deny.toml` and the text in ARCHITECTURE section 3.4.
Not covered: `lw-tls` and the features `cve` and `alerts`. That is task 0612.

## Done when

- [x] `scripts/check-portable.sh` checks the whole workspace, not a list, also with `--no-default-features`.
- [ ] `deny.toml` has the two new targets, and `cargo deny check` passes. A new licence or advisory is a question for the owner.
- [ ] CI is green for both targets; the time per target is in the report. If it is over 5 minutes, the patch adds a cache or a longer limit.
- [ ] ARCHITECTURE section 3.4 says what the check covers and what it does not (no test run, no link).
- [ ] Owned files: `scripts/check-portable.sh`, `deny.toml`, `docs/ARCHITECTURE.md`

Note (task 0495, ADR 0019): `lw-tls` uses `ring`, and `ring` compiles C also in `cargo check`. A cross check without
the SDK of the target must leave out `lw-tls` and the features that need it (`cve`, `alerts`). To check the TLS
features, use a native runner or an SDK. So "the whole
workspace, not a list" in the first box needs `--exclude lw-tls` and named features, or a native runner.

This command checks the most of the workspace without `lw-tls`:

```sh
RUSTFLAGS="-D warnings" cargo check --locked --workspace --exclude lw-tls --all-targets --no-default-features \
  --features linkwatch/router-audit,lw-core/clap,lw-core/test-util,lw-store/test-util,lw-web/ts \
  --target x86_64-pc-windows-msvc
```

Result, 2026-12-22, on a Mac without a Windows SDK, Rust 1.100.1: exit 0, no warning. It covers 17 of the 18 library
crates and the binary, with test code. It does not cover `lw-tls` and the code behind `cve` (`lw-router`, `lw-web`)
and `alerts` (`lw-notify`, `lw-run`). The same workspace with default features: exit 101, `ring`,
`fatal error: 'assert.h' file not found`. Not run on Linux.

## How to check

Full CI on the CI host. `--no-default-features` passes.

Rejects: an `ignore` or a licence in `deny.toml` that the owner did not approve.

Model: Sonnet. Owner-only file: **yes**, only if the job needs a cache or a longer limit; else no.
