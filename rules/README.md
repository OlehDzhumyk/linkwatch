# Core purity rules (ast-grep)

The core is the crates `crates/lw-model/` and `crates/lw-core/`. It has no clock, no files, no
tokio, no sockets, no subprocesses, and it imports no service, surface, adapter or extension
(ADR 0001). The imports and tokio need no rule: a core crate's `Cargo.toml` has no upward
dependency and no tokio dependency, so a wrong import or a `tokio::` path does not compile
(ADR 0007). W3 (task 0115) moved the last core module out of the root crate and removed the
`core-no-upward-import*` rules with it. The purity rules still check both
crates. One rule file bans one thing:

| rule | bans |
|---|---|
| `core-no-clock` | any `<type>::now`/`::today` (chrono, std, jiff, aliases), `.elapsed()`, any `chrono::Local`, `chrono::prelude::*`, jiff `TimeZone::system` |
| `core-no-fs` | `std::fs` (and so `File`), `Path` calls that ask the file system (`exists`, `metadata`, `read_dir`, ...) |
| `core-no-env` | `std::env` |
| `core-no-thread` | `std::thread` |
| `core-no-socket` | `TcpStream`, `UdpSocket`, `TcpListener`, `reqwest`, `hyper`, `socket2` |
| `core-no-process` | `std::process` |

Test code is not checked: files `tests.rs`, `*_tests.rs`, `test_util.rs`, folders `tests/`, and any
item marked `#[cfg(test)]`. Do not add a core file to the `ignores` of any rule.

## Add or change a rule

1. Copy a rule file. Keep `files` and `ignores` equal to the other rules.
2. Add `rule-tests/<id>-test.yml` with `valid` and `invalid` snippets.
3. Run `ast-grep test --skip-snapshot-tests`, `ast-grep scan --error` and
   `python3 tools/check-rule-globs.py`. A rule whose globs match no file passes the scan in
   silence; the last command fails then, and when a core file misses a rule. When a new core
   crate comes (or a crate moves), change the globs and `CORE_CRATES` there to the new paths.
   Without ast-grep: `scripts/install-ci-tools.sh` (see `scripts/ci.sh`).
