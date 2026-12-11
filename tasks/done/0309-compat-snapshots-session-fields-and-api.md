---
id: 0309
title: "1.0 C4 part 2: compat snapshots for the session field list and the API bindings"
status: done
priority: p1
size: s
depends:
branch: t3/w11-compat-on-base
---

## Why

docs/RELEASE-1.0.md C4. Part 1 (branch t3/road-to-1-0) adds snapshot tests for the config keys
(`crates/lw-config/src/compat_tests.rs`, `testdata/compat/config-keys.txt`) and the CLI tree
(`src/compat_tests.rs`, `testdata/compat/cli.txt`). The session field list (the JSON lines that
`lw-store` writes) and the web API types (ts-rs bindings) still change without a check.

## Done when

- [x] `testdata/compat/session-fields.txt`: every field path of every record kind, from a sample
      with every Option set (as `full()` in the config test); a test fails on a removed or renamed path.
- [x] `testdata/compat/api-fields.txt`: every field of the exported API types; same rule.
- [x] A new field needs one added line; the failure text says so.
- [x] Mutation: rename one field in each; the test fails (written in the Result).
- [x] The session field list covers the `wifi` and `host` streams (`WifiStation`, `HostSample`):
      a rename of one of their fields fails too (review 0308 r1 f2).

## How to check

`TARGET_VOLUME=lw-target-0309 sh scripts/verify-changed.sh`.

## Result

- `session-fields.txt`: the JSON lines (envelope, every record and event kind), `meta.json` and
  `heartbeat`. Test `crates/lw-store/src/compat_tests.rs`.
- `api-fields.txt`: every field and string value of the committed ts-rs bindings. Test
  `crates/lw-web/src/api/compat_tests.rs`. CI already fails when a binding differs from its type.
- The check command of this task (local Docker) was not used: the brief says CI host only.

Mutations (macOS, scratch copy; the product code of the branch did not change):

| Mutation | Gone (in the failure text) | New (text says "add one line for each") |
| --- | --- | --- |
| `Sample::pkt_delta` renamed to `packets` | `sample.pkt_delta` | `sample.packets` |
| `WifiStation::signal_avg_dbm` to `signal_mean_dbm` | `wifi.signal_avg_dbm` | `wifi.signal_mean_dbm` |
| `HostSample::load1` to `load_1m` | `host.load1` | `host.load_1m` |
| first field of the binding `SpeedRow.ts` to `renamed_field` | `SpeedRow.t` | `SpeedRow.renamed_field` |

## Follow-ups

- ts-rs does not delete the binding of a removed type. So the API test does not see the removal of a
  whole type that no other type refers to.
- Review 0309 r1 Opus f1 (should CONFIRMED): `summary.json` (written at `crates/lw-run/src/summary.rs:93`, read raw at `crates/lw-web/src/api/index.rs:52,63`) has no compat line; renaming `"verdict"` fails no test and `/api/sessions` then gives verdict null. Add its keys to a compat list (size S).
- Review 0309 r1 Opus f2 (nit PLAUSIBLE): `crates/lw-web/src/api/compat_tests.rs:236` treats a read as whole when it ends with `;`, but import lines end with `;` too; ts-rs truncates then writes with no lock across nextest processes. Check for the `export type` line instead.
