---
id: 0711
title: "Load test 4: `linkwatch load-test` on the console"
status: todo
priority: p3
size: m
depends: 0709, 0720
branch:
---

## Why

The first version that a person can use: two numbers, the delay of the router, and "at least" when a device was the limit.
The owner accepted [docs/design/load-and-pair-tests.md](../docs/design/load-and-pair-tests.md) (2026-12-22). No work before the pause ends.
Specification: sections 4, 5.2 (rows 1 to 6) and 7 of that document.

## Done when

- [ ] `sudo linkwatch load-test <meter>`, `load-test <meter> <meter>`, `<meter>:wifi`, `<meter>:cable`, `--this`, `--port` and `load-test stop`. The question comes before the load, the result after it, in English and Ukrainian. Texts: section 4.1.
- [ ] No command and no text asks for a code. Test: a full test between two paired services needs one "y" and no input on the second device.
- [ ] A device with two paths and no name: the command asks. It never selects one without a word.
- [ ] Rows 1 to 6 of the table of section 5.2 as a pure function with a table test. Rows 7 to 10 print "We cannot tell" with the values that were not read.
- [ ] A slow receiver gives "At least N Mbit/s. The other device could not go faster". No text of this test contains a statement about the provider (test on all rows).
- [ ] Refused, each with its reason: open outage and 60 s after it, own traffic above 1 Mbit/s on either device, a speed test, a scan, `calibrate`, a Wi-Fi without a password, a path that is not the session network.
- [ ] Ctrl-C at the console, and `load-test stop` on either device, stop both within 2 s, and the screen says "Not measured", not a smaller number.
- [ ] A port that is blocked in both directions gives "Not measured" with the words about the firewall, and it stores no outage.
- [ ] A name that is not paired gives a text that names `linkwatch meters add`. No running service here: the text says how to start it. Both send no packet.
- [ ] A normal user gets a text that names `sudo`, not "Not measured".
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying". One run in local Docker with two containers of an own network: pair, test, stop in the middle of a second test.

Files you own: new `src/cli/load_test.rs`, `src/cli/mod.rs`, `src/main.rs`, new `crates/lw-core/src/analyze/load_place.rs`, `README.md`, `docs/**` for the command list, `CHANGELOG.md`, `tasks/0711-*.md`
