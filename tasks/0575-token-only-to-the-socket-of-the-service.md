---
id: 0575
title: Commands send the owner token only to a socket of the service user
status: done
priority: p1
size: s
depends: 0566
branch: t3/task-0575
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

## Answers

Method: works. Facts from a throwaway container (Linux 7.0, root plus the uids 4001, 4002 and 4005, Python sockets,
`/proc/net/tcp` and `tcp6` read after each step). The tests are in `crates/lw-check/src/service_socket_tests.rs`
(`S:`) and `src/cli/web_approve/tests.rs` (`C:`).

1. **Rows.** A listener (state `0A`) on the port can take an IPv4 connection when its address is the exact address,
   `0.0.0.0`, the IPv4-mapped form (`::ffff:a.b.c.d`, only in `tcp6`) or `[::]`. An IPv6 connection: the exact address or
   `[::]`. The table does not show `IPV6_V6ONLY`, so each `[::]` row counts. The kernel prints each 32-bit word of an
   address in the byte order of the host (`127.0.0.1` is `0100007F` on x86 and ARM) and the port as a number.
   Two listeners of different users on one port: `bind` gives `EADDRINUSE` for `127.0.0.1` beside `0.0.0.0`, also with
   `SO_REUSEADDR` or `SO_REUSEPORT`. One pair passes: `0.0.0.0` of one user and a v6-only `[::]` of another. The rule
   refuses it, so a local user can block the commands but gets nothing.
   `S: a_listener_that_can_take_the_connection_must_belong_to_the_service`, `S: the_kernel_tables_show_each_kind_of_listener`.
2. **Service user.** The owner of the data directory. systemd (`StateDirectory`) and the package give it to `linkwatch`; a
   service that a developer starts has a directory of the developer. No new right: who owns that directory can write the
   key file in it and has full access already (ADR 0021). Uid 0 is accepted: root reads the token already, and
   `sudo linkwatch run` is a root socket. Uid 65534 is never the service user: the kernel shows it for each user that a
   user namespace does not know (seen with `unshare -U`). `S: the_service_user_is_the_owner_of_the_data_dir`.
3. **Not readable.** `hidepid=2` does not hide the tables (read as uid 4005). `subset=pid` and a system that is not
   Linux have no `/proc/net`. A missing file, no header, a short row, a bad number and no matching row all refuse. A
   kernel that starts with `ipv6.disable=1` has no `tcp6`, so the commands refuse there too (LIMITS).
   `S: a_table_that_is_missing_or_does_not_parse_refuses`.
4. **Check and send.** Listener checks before and after the connect do not close the gap: a program can accept, close its
   listener and wait for the service to start. The row of the accepted connection closes it. One connection
   carries all: check the listeners, connect, ask for the public marker, check the listeners again **and** the server
   side of this connection, then send the token on it. That row must be `ESTABLISHED`, have an inode and belong to the
   service user. Before `accept` the inode is 0 (the uid was the uid of the listener here, older kernels show
   0), so such a row is refused. After an `accept` by a process the uid is the uid of that process, also when another
   user made the listener. **After an accept by the kernel the uid can be 0 while another user holds the connection**
   (the TCP socket under an `AF_SMC` listener; from the review, not reproduced: the test kernel has no `AF_SMC`). So
   uid 0 on this row counts only when a listener that can take the connection is of root too.
   `S: the_other_end_of_the_connection_must_be_accepted_by_the_service`,
   `S: a_connection_counts_only_after_the_service_accepted_it`, `C: a_change_after_the_connect_sends_no_token`.
   **Limit that stays:** root started the service by hand. Then uid 0 is right for the service, and the row cannot
   tell it from a socket that the kernel accepted for another user. That user gets the token only in one case: the
   service stops after the first check, the user takes the connection in this way, and root starts the service again
   before the second check. The installed service runs as `linkwatch` and does not have this limit.

## State table

| # | Case | Result |
|---|---|---|
| 1 | The service listens (`127.0.0.1`, `0.0.0.0`, `[::]`, LAN address), its user owns the data directory | sent |
| 2 | Root started the service by hand; the directory belongs to `linkwatch` | sent (uid 0) |
| 3 | A developer started it with an own data directory | sent (own uid) |
| 4 | The service is stopped, nobody listens | not sent: start the service |
| 5 | The service is stopped, another user holds the port and answers the marker | not sent, no connection made |
| 6 | Two listeners can take the connection, one is of another user | not sent, no connection made |
| 7 | Another program of the service user or of root holds the port | not sent: no marker |
| 8 | A table is missing, unreadable or has a row that does not parse | not sent, no connection made |
| 9 | The data directory is missing, or its owner is uid 65534 | not sent, no connection made |
| 10 | The listener changes between the first check and the send | not sent: second check |
| 11 | The connection is not accepted, or goes elsewhere (port forward, firewall rule) | not sent: no row with an inode |
| 12 | The listener is of root, a worker of another user accepts | not sent: uid of the accepted row |
| 13 | Not Linux | not sent, no connection made |
| 14 | The accepted row has uid 0, no listener of root can take the connection | not sent: the kernel can have accepted for another user |
| 15 | The listener is of root, the service user accepts | sent |

## Done when

- [x] The four answers are in this file, each with the command or the test that shows it.
- [x] One function decides, in `web_approve::reach` or `exchange`, so each command that sends the token uses it.
- [x] The token leaves the process only if every listening socket that can receive the connection belongs to
      the service user (or root, if answer 2 says so).
- [x] In all other cases the command sends nothing, exits with 1 and says why and what to do. No text holds the token.
- [x] The threat table in the spec, the "Bad / cost" line in ADR 0021, LIMITS and CHANGELOG say what is true now.

## How to check

Rejects: a listener of another user that answers the marker receives a byte of the token, or an unreadable
table lets the command send it.

Table tests of the parser and the rule with text of both files (documentation addresses). One test with a real
listener and a wrong expected uid: the listener records no `Authorization` header.

Model: Opus (credential, unknown method).
