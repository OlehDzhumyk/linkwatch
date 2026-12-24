---
id: 0756
title: "macOS observer, part 1a: the probes bind to an interface and read their answers"
status: todo
priority: p1
size: m
depends: 0612
branch:
---

## Why

Split from 0678 (coordinator, 2026-12-23). This part needs neither the writer 0632 nor `unsafe`.
The echo code of Linux reads each IPv4 answer on a Mac as a loss, because the answer has the IP header (MF3 of [docs/design/platform-facts.md](../docs/design/platform-facts.md)).
`linkwatch run` still refuses on macOS after this task.

## Done when

- [ ] Each probe binds to its interface by index on macOS (`socket2`), for IPv4 and IPv6.
- [ ] An echo to 127.0.0.1 and to ::1 gives a time on a Mac, not a loss (red without the change). The TTL comes from the answer.
- [ ] The four differences of section 2.5 of the facts are built. An answer to another program does not end the wait and does not move the deadline.
- [ ] IPv6 path MTU without root reads as `permission`, never as a value.
- [ ] Linux gives the same bytes and results. No golden file changes. No `unsafe`, no new dependency.

## How to check

The tests of `lw-sense` on the development Mac (loopback only; Wi-Fi stays on); `sh scripts/check-portable.sh aarch64-apple-darwin` and the Windows target; the checks of AGENTS.md "Verifying".
Brief: items 1 and 2 of the brief of 0678.

Files you own: `crates/lw-sense/src/probe/**`, `docs/design/platform-facts.md`, `CHANGELOG.md`, `tasks/0756-*.md`
