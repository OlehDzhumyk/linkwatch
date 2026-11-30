# Core purity rules (ast-grep)

The core is the crate `crates/lw-model/` and, in the root crate, `src/classify.rs`, `src/classify/`,
`src/analyze/`, `src/verdict/` and `src/compare.rs`. It has no clock, no files, no tokio, no
sockets, no subprocesses, and it imports no service, surface, adapter or extension (ADR 0001).
A core crate needs no upward-import rule: its `Cargo.toml` has no upward dependency, so a wrong
import does not compile (ADR 0007). The purity rules still check it. One rule file bans one thing:

| rule | bans |
|---|---|
| `core-no-clock` | any `<type>::now`/`::today` (chrono, std, jiff, aliases), `.elapsed()`, any `chrono::Local`, `chrono::prelude::*`, jiff `TimeZone::system` |
| `core-no-fs` | `std::fs` (and so `File`), `Path` calls that ask the file system (`exists`, `metadata`, `read_dir`, ...) |
| `core-no-env` | `std::env` |
| `core-no-thread` | `std::thread` |
| `core-no-tokio` | `tokio` |
| `core-no-socket` | `TcpStream`, `UdpSocket`, `TcpListener`, `reqwest`, `hyper`, `socket2` |
| `core-no-process` | `std::process` |
| `core-no-upward-import*` | a path from the crate root that goes on into anything but the core (below) |

Test code is not checked: files `tests.rs`, `*_tests.rs`, `test_util.rs`, folders `tests/`, and any
item marked `#[cfg(test)]`.

## Upward imports

A path from the crate root may only go on into `model`, `classify`, `analyze`, `verdict`, `compare`
or `msg` (the `msg!` macro). The root is `crate::`, and also a `super::` chain that reaches it. No
glob of the root (`use crate::*;`), no second name for it (`use crate as r;`,
`extern crate self`), no `#[path]` module and no `include!`. Paths in macro arguments count too.

Where a `super::` chain ends depends on the file, so one rule covers one depth
(`rule-utils/upward-path-*.yml` hold the forms, one util per root):

| rule | files | root |
|---|---|---|
| `core-no-upward-import` | every core file | `crate::`, three or more `super::` |
| `core-no-upward-import-super1` | `src/classify.rs`, `src/compare.rs`, `src/<core>/mod.rs` (one level down) | `super::` |
| `core-no-upward-import-super2` | `src/<core>/<file>.rs` (two levels down) | `super::super::` |
| `core-no-upward-import-super2-mod` | `src/<core>/<dir>/mod.rs` (two levels down) | `super::super::` |

So `use super::*;` in `src/analyze/engine.rs` (that is `analyze::*`) is fine, and the same line in
`src/analyze/mod.rs` (that is `crate::*`) fails. A file three or more levels down may use
`super::super::` freely. An ast-grep `*` also matches `/`, so the depth lists use exact names and
ignores; `tools/check-rule-globs.py` (CI) fails when a core file falls outside them. Not covered:
an inline non-test `mod x { ... }` adds a level the rules do not see (the core has none).

## The allowlist (known debt)

`core-no-upward-import-debt-<name>` held the imports that existed, one rule per debt path. None is left (W3).
Each covers only the files that hold that import, and allows only that exact path there. Every
other import in those files fails, and `core-no-upward-import` covers all other core files. Each
rule names the task that removes it. Rules for the list:

1. A debt rule may be deleted. Do not add one. Fix the import (move the code to a lower layer).
2. When a task removes an import, delete its rule, its rule test and its files in the `ignores`
   of `core-no-upward-import` in the same commit.
3. Do not add a core file to `ignores` of any rule.

## Add or change a rule

1. Copy a rule file. Keep `files` and `ignores` equal to the other rules.
2. Add `rule-tests/<id>-test.yml` with `valid` and `invalid` snippets.
3. Run `ast-grep test --skip-snapshot-tests`, `ast-grep scan --error` and
   `python3 tools/check-rule-globs.py`. A rule whose globs match no file passes the scan in
   silence; the last command fails then, and when a core file misses a rule. After a move
   (W1..W11), change the globs and `CORE_MODULES` there to the new paths.
   Without ast-grep: `scripts/install-ci-tools.sh` (see `scripts/ci.sh`).
