---
id: 0846
title: "The service tries a busy web port again"
status: doing
priority: p2
size: s
depends: 0830
branch: t3/task-0846
---

## Why

When the port of the web UI is busy at the start, the service logs "web UI not available" one time and measures on. When the port is free later, nothing listens until a restart, and a restart makes a gap in the measurement. Since task 0830 the `web` commands name this cause; the service still does not repair it.

## Done when

- [ ] The service tries the port again with a pause that grows to a named limit. The UI works after the port is free, without a restart.
- [ ] The journal has one line for the busy port and one when the server starts, not one for each try.
- [ ] READY does not wait for the later tries. A stop ends the wait at once. No tick is delayed.
- [ ] The text of `src/cli/web_down.rs`, `docs/INSTALL.md` and `docs/LIMITS.md` say the new behaviour.

## How to check

A test holds the port, starts the service, frees the port and gets an answer of the UI. It is red before the change.
