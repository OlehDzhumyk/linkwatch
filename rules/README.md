# Core purity rules (ast-grep)

The core is `src/model.rs`, `src/classify.rs`, `src/classify/`, `src/analyze/`, `src/verdict/` and
`src/compare.rs`. It has no clock, no files, no tokio, no sockets, no subprocesses, and it imports
no service, surface, adapter or extension (ADR 0001). One rule file bans one thing:

| rule | bans |
|---|---|
| `core-no-clock` | `Utc::now`, `Local::now`, `SystemTime::now`, `Instant::now`, any `chrono::Local` |
| `core-no-fs` | `std::fs` (and so `File`) |
| `core-no-tokio` | `tokio` |
| `core-no-socket` | `TcpStream`, `UdpSocket`, `TcpListener`, `reqwest`, `hyper` |
| `core-no-process` | `std::process` |
| `core-no-upward-import` | `crate::<module>` of a service, surface, adapter or extension (`utils/banned-upward-import.yml`) |

Test code is not checked: files `tests.rs`, `*_tests.rs`, `test_util.rs`, folders `tests/`, and any
item marked `#[cfg(test)]`.

## The allowlist (known debt)

`core-no-upward-import-debt` holds the imports that exist today. It covers only the files named in
its `files` list, and it allows only the paths named in its `not` list. Every other import there
fails, and `core-no-upward-import` covers all other core files. Each entry names the task that
removes it. Rules for the list:

1. An entry may be deleted. Do not add an entry. Fix the import (move the code to a lower layer).
2. When a task removes an import, delete its entry and its file in the same commit.
3. Do not add a core file to `ignores` of any rule.

## Add or change a rule

1. Copy a rule file. Keep `files` and `ignores` equal to the other rules.
2. Add `rule-tests/<id>-test.yml` with `valid` and `invalid` snippets.
3. Run `ast-grep test --skip-snapshot-tests` and `ast-grep scan --error`.
   Without ast-grep: `scripts/install-ci-tools.sh` (see `scripts/ci.sh`).
