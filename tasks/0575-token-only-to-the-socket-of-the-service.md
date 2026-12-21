---
id: 0575
title: Commands send the owner token only to a socket of the service user
status: todo
priority: p1
size: s
depends: 0566
branch:
---

## Why

`web approve`, `web guests` and `web revoke` send the owner token as Bearer to the port. The probe before it
(`web_access::ui_answers`) only looks for a public marker. When the service is stopped, any local user can
hold the port, answer the marker and get the token: full access. 0567 and 0571 add more such commands.
Spec: `docs/design/home-mode.md` §7, "Local non-root user". Same release as 0567.

**The method is not tested.** Idea: read the owner uid of the listening socket from `/proc/net/tcp` and
`/proc/net/tcp6`, and compare it with the uid of the service.

## Verify first

Write the answers in this file before the code. If one answer breaks the method, stop and report.

1. **IPv4 and IPv6.** Which rows can receive the connection: the exact address, `0.0.0.0`, `[::]` that also takes
   IPv4 (IPv4-mapped addresses). The byte order of the addresses. Two listeners on one port.
2. **The service user.** Where its uid comes from without a subprocess: for example the owner of the data
   dir, or the user `linkwatch`. What is right for a service that root or a developer starts by hand.
   Whether uid 0 is accepted (root can read the token already).
3. **Not readable.** A missing or unreadable table (`hidepid`, a container, not Linux), a row that does not
   parse and no matching row: each must fail closed.
4. **The time between check and send.** Whether a check before and after the connect, on the same connection,
   closes the gap. A connection that is not accepted yet can show uid 0: do not trust its own row.

## Done when

- [ ] The four answers are in this file, each with the command or the test that shows it.
- [ ] One function decides, in `web_approve::reach` or `exchange`, so each command that sends the token uses it.
- [ ] The token leaves the process only if every listening socket that can receive the connection belongs to
      the service user (or root, if answer 2 says so).
- [ ] In all other cases the command sends nothing, exits with 1 and says why and what to do. No text holds the token.
- [ ] The threat table in the spec, the "Bad / cost" line in ADR 0021, LIMITS and CHANGELOG say what is true now.

## How to check

Rejects: a listener of another user that answers the marker receives a byte of the token, or an unreadable
table lets the command send it.

Table tests of the parser and the rule with text of both files (documentation addresses). One test with a real
listener and a wrong expected uid: the listener records no `Authorization` header.

Model: Opus (credential, unknown method).
