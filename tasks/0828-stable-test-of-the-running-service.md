---
id: 0828
title: "The test of the commands and the running service does not fail by chance"
status: doing
priority: p2
size: s
depends:
branch: t3/task-0828
---

## Why

The merge CI of 0649 was red one time: `cli::wire::tests::the_commands_reach_the_running_service` said "The linkwatch service does not answer". The same tree was green in the next run. The merge does not change this code. The cause is not proved. Two candidates:

1. The test takes a free port, gives it back and lets the service take it again. Another test can take it between.
2. The test waits for two measurements and then thinks that the web server listens. On a busy host this can be false.

## Done when

- [ ] The cause is proved: force each candidate, and compare the error text with the text above. If none gives it, write what you found and stop.
- [ ] The test does not depend on a free port that it gave back, and it waits for the web server itself, with a time limit. No longer sleep in place of a cause.
- [ ] If a real start of the service can show the same error to a person (a command right after `systemctl start`), say so in the report and open a follow-up. Do not hide it in the test.
- [ ] A search for the same port pattern in other tests: one row each in the report, repaired or why it is safe.

## How to check

The test 200 times on a CI host beside other load: 0 failures. Before the repair: the count of failures in the same run. Full CI.

Files you own: `src/cli/wire/tests.rs`, `src/cli/wire.rs`, `crates/lw-web/src/**`, `CHANGELOG.md`, `tasks/0828-*.md`
