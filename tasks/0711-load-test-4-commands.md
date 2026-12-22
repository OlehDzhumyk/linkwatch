---
id: 0711
title: "Load test 4: `linkwatch load-test receive` and `load-test run`"
status: blocked
priority: p3
size: m
depends: 0709, 0710
branch:
---

## Why

The first version that a person can use: two numbers, the delay of the router, and "at least" when a device was the limit.
Blocked: owner decisions and the pause (owner 2026-12-22). It waits for D1 to D4 of [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) and for the word that work can start.
Specification: sections 4, 5.2 (rows 1 to 6) and 7 of that document.

## Done when

- [ ] The two commands, the question before the load, and the result on both screens, in English and Ukrainian. Texts: section 4.1.
- [ ] Rows 1 to 6 of the table of section 5.2 as a pure function with a table test. Rows 7 to 10 print "We cannot tell" with the values that were not read.
- [ ] A slow receiver gives "At least N Mbit/s. The other device could not go faster". No text of this test contains a statement about the provider (test on all rows).
- [ ] Refused, each with its reason: open outage and 60 s after it, own traffic above 1 Mbit/s on either device, a speed test, a scan, `calibrate`, a Wi-Fi without a password, a path that is not the session network.
- [ ] Ctrl-C on either side stops both within 2 s, and the screen says "Not measured", not a smaller number.
- [ ] `receive` ends after 5 minutes without a test, and after one test. The port is closed then (test).
- [ ] A blocked port gives "Not measured" with the words about the firewall, and it stores no outage.
- [ ] Without a running service the test runs, and the text says that no session has the result.
- [ ] The normal user cannot bind to the interface: the text names `sudo`. The brief says if this case exists.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host. One run of both commands on one host in local Docker, over two containers of its own network.

Files you own: new `src/cli/load_test.rs`, `src/cli/mod.rs`, `src/main.rs`, new `crates/lw-core/src/analyze/load_place.rs`, `README.md`, `docs/**` for the command list, `CHANGELOG.md`, `tasks/0711-*.md`
