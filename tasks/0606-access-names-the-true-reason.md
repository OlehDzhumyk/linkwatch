---
id: 0606
title: "CLI: the reason \"not found\" or \"permission denied\" is true for a link, a trailing slash and a dot"
status: done
priority: p3
size: s
depends: 0604
branch: t3/task-0606
---

## Why

Review 0604 round 2 (g1, g2, g3). The commands fail correctly, but the text can name a wrong reason.

## Done when

Each box starts with a test row that fails on master.

- [x] g1: `analyze s1`, where `s1` in an open current directory is a link to a session in a closed folder, says "permission denied". "Denied" for a bare name is dropped only when the current directory itself cannot be searched (`crates/lw-session/src/access.rs:48`).
- [x] g1: a bare name in a closed current directory does not say "no such folder", because the system did not let us look there.
- [x] g2: a name with `/` (`sess/`) is a path, not a bare name (`access.rs:52`).
- [x] g3: `evidence .` in a closed current directory does not say "no session ." (`crates/lw-session/src/lib.rs:239`).
- [x] A valid bundle key and a valid session id in a closed current directory still work (0604 f1).
- [x] Owned files: `crates/lw-session/src/access.rs`, `crates/lw-session/src/lib.rs`, `src/cli/evidence.rs`, `src/cli/evidence/tests.rs`, `src/cli/reports.rs`, `CHANGELOG.md`, `tasks/0606-*.md`

## How to check

Full CI on the CI host. On a real host: `sudo -u linkwatch linkwatch evidence <key>` in a home directory of mode 0700.
