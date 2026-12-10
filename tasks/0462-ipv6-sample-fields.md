---
id: 0462
title: 0228b: IPv6 fields in Sample and LinkState and their use in the tick (collect only)
status: todo
priority: p1
size: m
depends: 0228
branch:
---

## Why

Split from 0228 on 2026-12-09 (worker w60 blocked report): ADR 0012 adds 5 fields to `Sample` (`gw6`, `net6`, `tcp6`, `dns6`, `state6`) and 3 to `LinkState` (`ipv6`, `ipv6_dad_failed`, `gateway6`). About 32 files build these structs with full literals (no `..`), across lw-core, lw-live, lw-run, lw-session, lw-store, lw-web, lw-sense. One mechanical change in all of them conflicts with every parallel worker, so it runs alone in a quiet slot. Part a (0228) adds the probe functions, config, ADR addendum and warnings. Owner D2: collect only. Kind: collector. Model: Opus.

## Done when

- [ ] 0480 r1 f1 (session choice): the new sample keys of this task (`internet6`, `tcp6`, any IPv6 config key) are NOT in `MAY_BE_ABSENT` (crates/lw-run/src/session_choice.rs); a session stored before this task does not continue under IPv6 probing. Fix the row comment at session_choice.rs:39 to say this.

- [ ] Choose: IPv6 fields in one struct with `#[serde(flatten)]` (1 line per literal) or direct fields; measure the read cost of a 2-day, 2-path session for the chosen form on the CI host and write it here.
- [ ] Every literal gets the new fields; JSON names as ADR 0012; old sessions read (fields absent); `session-fields.txt` appended.
- [ ] The tick runs the 0228 probes per path with own timeouts and never delays the IPv4 tick (test).
- [ ] Hot-added paths (0434, 0457) get the IPv6 round too (test).
- [ ] Config targets `internet6` and `tcp6`, and the NAT64 refusal (ADR 0012); `config-keys.txt` appended.
- [ ] The `dns6` resolver set: IPv6 DNS servers from the resolver set are probed with AAAA (no address in logs).
- [ ] Link state reads `/proc/net/if_inet6` and `/proc/net/ipv6_route` (crates/lw-sense/src/link.rs).
- [ ] No new Verdict, cause, Attribution, headline or flag; golden diff empty.

## How to check

Full CI on the CI host; local golden check; perf test `sixty_day` (coordinator).

## Follow-ups from 0228 review r2

- f1 (should): the IPv6 TCP connect maps an immediate `connect(2)` error (local `prohibit` route, LSM/BPF denial: EACCES/EPERM; `blackhole` route: EINVAL) as network loss, while ICMPv6 and DNS keep it local. Do the non-blocking connect by hand (socket2): an immediate error uses `Stage::Open`, only the error after EINPROGRESS uses `Stage::TcpConnect`. Fix before 0462 records IPv6 data.
- f2 (nit): a local OUTPUT `REJECT --reject-with icmp6-adm-prohibited` looks like a router reject (EACCES at recv). Read the error origin (IPV6_RECVERR, SO_EE_OFFENDER) or state the trade-off in ADR 0012.
- f3 (nit): ADR 0012 addendum (line ~234) must state the by-stage rule; CHANGELOG must name `prohibited` and `tcp_failed`.
