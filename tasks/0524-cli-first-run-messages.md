---
id: 0524
title: "CLI first-run messages: permission errors say 'use sudo', check shows all lines with no interface, mark says what happened"
status: done
priority: p3
size: s
depends:
branch: t3/task-0523
---

## Why

Journey audit J1 (task 0517, gaps G7, G8, G11). Run of the 1.0.0 .deb on 2026-12-13, as a user
that is not root and not in the `linkwatch` group:
- `linkwatch sessions` printed nothing and no error (the data dir is 0750).
- `linkwatch support-report /var/lib/linkwatch/<session>` said "session directory not found"
  for a directory that exists.
And as root:
- With no interface to monitor, `check` printed one `FAIL interfaces` line and stopped
  (`crates/lw-check/src/lib.rs`, early `return`): no `icmp permission`, `data dir` or
  `web token` line, so the person fixes one problem, runs it again and finds the next.
- `linkwatch mark` printed "mark sent: linkwatch records it within 5 s while it runs." also
  when the service then refused it (`TooSoon` inside 10 s of a web mark; only a journal line
  `a mark request of the CLI made no mark`), and also when the service is stopped.
Kind: behaviour (CLI text). Model: Sonnet.

## Done when

- [x] `sessions`, `analyze`, `compare` and `support-report` print "permission denied: run with
      sudo, or as a member of the linkwatch group" with a non-zero exit when the data dir or a
      session dir cannot be read. A test with a dir of mode 0000 fails on master (empty output
      or "not found").
- [x] `check` with no interface prints the `FAIL interfaces` line and then the host lines that
      need no interface (`icmp permission`, `data dir`, `clock`, `web token`, `web port`). A test
      fails on master (it finds no `data dir` line).
- [x] `mark` waits up to the intake time (5 s) for the result when the service runs and prints
      it: recorded, merged with mark `<id>` (too soon), or not running. A test with a refused
      request fails when the output says "sent" only.
- [x] EN text; CHANGELOG `Unreleased`.

## How to check

`cargo test` on the CI host (lw-check, the CLI tests). Put the early `return` back: the check test
fails.
