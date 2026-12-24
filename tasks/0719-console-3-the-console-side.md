---
id: 0719
title: "Console 3: the list of meters, `add`, `forget`, `rename`"
status: todo
priority: p3
size: m
depends: 0718
branch:
---

## Why

The first useful step: two devices in one list, with state, version and clock difference. The first `add` makes the device the console.
Accepted by the owner, 2026-12-23. No work before the pause ends.
Specification: sections 1 to 4, 7, 9 and the tables P, G1 and R of section 11 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] `sudo linkwatch meters` (list), `meters add <address>`, `meters forget <name>`, `meters rename <name> <new>`. Texts: section 14. The code is asked for, never an argument and never in a log (test). After a wrong code it asks again and shows the tries left, at most 5.
- [ ] `meters.toml`, 0600, written in one step. Without the file no loop runs and no request leaves the device (test: a home with one device sends nothing).
- [ ] One look at each meter every 60 s, one request at a time for each meter. A meter that does not answer never delays a tick or the look at another meter (test with a meter that takes the connection and says nothing).
- [ ] The list shows: name, place, state, version, last answer, clock difference with its error. No answer: "no answer since", never "good" and never 0.
- [ ] The look measures the clock difference (section 7). Test: a meter that is 90 s ahead and answers after 40 ms gives +90 s, error at most 20 ms. The system clock is not touched.
- [ ] Another device answers at the address of a meter: "does not answer", and its data are nowhere in the list.
- [ ] Rows P8, P10 and R1 to R4. R3: the console process restarted between `forget` and the return of the meter, and the meter still gets the order.
- [ ] `add` of an address outside the private ranges is refused. A name is refused: only an address.
- [ ] A test over loopback with two services in one process: pair, look, restart of each side, look again.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying". One run in local Docker with two containers of an own network: `allow`, `add`, list, `forget`.

Files you own: `crates/lw-run/src/meters/**`, `crates/lw-config/src/**` (new file for `meters.toml`), `src/cli/meters.rs`, `README.md`, `docs/**` for the command list, `CHANGELOG.md`, `tasks/0719-*.md`
