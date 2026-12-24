---
id: 0718
title: "Console 2: a meter lets one console in, and can leave it"
status: todo
priority: p3
size: m
depends: 0717
branch:
---

## Why

The confirmation of a new meter is a command on the meter itself. So ADR 0021 stays: only the host gives rights.
Accepted by the owner, 2026-12-23. No work before the pause ends.
Specification: sections 2.1, 3, 4, 10 and the tables P and R of section 11 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] `sudo linkwatch meters allow [--view]` prints the addresses, the rights and a code of 4 digits, and waits 5 minutes. Each 60 s a new code replaces it in the same line; without a terminal, on a new line. `sudo linkwatch meters leave` ends the pairing. Texts: section 14, English and Ukrainian.
- [ ] Commands reach the service by request files (the pattern of `mark_intake.rs`), read every 0.5 s. A normal user cannot write one, and gets a text that names `sudo`. Nothing uses `/proc/net/tcp`.
- [ ] `console.toml`, 0600, written in one step (new file, then rename). A broken file gives "no console" and one log line. The keys of the browsers work as before.
- [ ] The routes `/api/link/{pair,state,leave}` on the present listener. No console and no open pairing: 404. A request without a good signature: 401 with an empty body. Body above 4 KB: refused before the check.
- [ ] A `host` cookie, a `full` key and "everyone" at home get 401 on `/api/link/*`. A console key gets 401 on each other route. One test goes through the whole route table, so a new route without a rule is red.
- [ ] No answer of `/api/link/*` holds a key, a token, a device of the history (ADR 0026) or a router fact (test on the bytes of each route).
- [ ] The window ends with the command: Ctrl-C at once, a killed command after 90 s at most. After 5 wrong tries it closes, and both sides say it. No code is in the journal or in an error text.
- [ ] Rows P1 to P9 (with P3a to P3d) and R5 of section 11 as tests with a simulated console. P6: the old console works until the proof of the new one, and gets 401 after it.
- [ ] A new owner token ends the pairing. 90 days without a good request end it only with a synchronized clock.
- [ ] `console.toml` and the request folder are not in a support pack, an evidence bundle or a session (test over the file lists).
- [ ] `allow` with the listener only on `127.0.0.1`: the text says so, and no code is made.
- [ ] A device without a console: no file, no new line in the journal, same answers of all old routes.
- [ ] ADR "One console, paired once, signed requests". `docs/LIMITS.md`: a listener can read the state; two devices from one disk.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; the checks of AGENTS.md "Verifying". One run in local Docker with `verify-linkwatch`: a service without a console gives the same result as before.

Files you own: `crates/lw-config/src/**` (new file for `console.toml`), new `crates/lw-run/src/meters/**`, new `crates/lw-web/src/link_routes.rs`, `crates/lw-web/src/access.rs`, `crates/lw-web/src/api/mod.rs`, new `src/cli/meters.rs`, `src/cli/mod.rs`, `src/main.rs`, `docs/adr/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0718-*.md`
