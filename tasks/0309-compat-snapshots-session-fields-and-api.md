---
id: 0309
title: "1.0 C4 part 2: compat snapshots for the session field list and the API bindings"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

docs/RELEASE-1.0.md C4. Part 1 (branch t3/road-to-1-0) adds snapshot tests for the config keys
(`crates/lw-config/src/compat_tests.rs`, `testdata/compat/config-keys.txt`) and the CLI tree
(`src/compat_tests.rs`, `testdata/compat/cli.txt`). The session field list (the JSON lines that
`lw-store` writes) and the web API types (ts-rs bindings) still change without a check.

## Done when

- [ ] `testdata/compat/session-fields.txt`: every field path of every record kind, from a sample
      with every Option set (as `full()` in the config test); a test fails on a removed or renamed path.
- [ ] `testdata/compat/api-fields.txt`: every field of the exported API types; same rule.
- [ ] A new field needs one added line; the failure text says so.
- [ ] Mutation: rename one field in each; the test fails (written in the Result).
- [ ] The session field list covers the `wifi` and `host` streams (`WifiStation`, `HostSample`):
      a rename of one of their fields fails too (review 0308 r1 f2).

## How to check

`TARGET_VOLUME=lw-target-0309 sh scripts/verify-changed.sh`.
