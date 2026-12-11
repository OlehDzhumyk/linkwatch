---
id: 0462
title: 0228b: IPv6 fields in Sample and LinkState and their use in the tick (collect only)
status: done
priority: p1
size: m
depends: 0228
branch: t3/w98-0462
---

## Why

Split from 0228 on 2026-12-09 (worker w60 blocked report): ADR 0012 adds 5 fields to `Sample` (`gw6`, `net6`, `tcp6`, `dns6`, `state6`) and 3 to `LinkState` (`ipv6`, `ipv6_dad_failed`, `gateway6`). About 32 files build these structs with full literals (no `..`), across lw-core, lw-live, lw-run, lw-session, lw-store, lw-web, lw-sense. One mechanical change in all of them conflicts with every parallel worker, so it runs alone in a quiet slot. Part a (0228) adds the probe functions, config, ADR addendum and warnings. Owner D2: collect only. Kind: collector. Model: Opus.

## Done when

- [x] 0480 r1 f1 (session choice): the new sample keys of this task (`internet6`, `tcp6`, any IPv6 config key) are NOT in `MAY_BE_ABSENT` (crates/lw-run/src/session_choice.rs); a session stored before this task does not continue under IPv6 probing. Fix the row comment at session_choice.rs:39 to say this.

- [x] Choose: IPv6 fields in one struct with `#[serde(flatten)]` (1 line per literal) or direct fields; measure the read cost of a 2-day, 2-path session for the chosen form on the CI host and write it here.
- [x] Every literal gets the new fields; JSON names as ADR 0012; old sessions read (fields absent); `session-fields.txt` appended.
- [x] The tick runs the 0228 probes per path with own timeouts and never delays the IPv4 tick (test).
- [x] Hot-added paths (0434, 0457) get the IPv6 round too (test).
- [x] Config targets `internet6` and `tcp6`, and the NAT64 refusal (ADR 0012); `config-keys.txt` appended.
- [x] The `dns6` resolver set: IPv6 DNS servers from the resolver set are probed with AAAA (no address in logs).
- [x] Link state reads `/proc/net/if_inet6` and `/proc/net/ipv6_route` (crates/lw-sense/src/link.rs).
- [x] No new Verdict, cause, Attribution, headline or flag; golden diff empty.

## Design choice (measured)

`#[serde(flatten)]` structs `Sample6` and `Link6` (crates/lw-model/src/model/ipv6_fields.rs).
Read cost on the CI host (sugarlap, dev profile, ignored test `v6_read_cost`, 345,600 sample
lines = 2 days, 2 paths, 1 s; best of 3, rounds in turn):

| Lines | today | direct | flatten | flatten / direct |
|---|---|---|---|---|
| without IPv6 values | 9.393 s | 9.404 s | 9.589 s | 1.02 |
| with IPv6 values | 11.688 s | 12.554 s | 13.230 s | 1.05 |

Flatten costs 2-5 % in this run, inside the noise of a shared host (a Mac release build gave
0.91-1.13 over 3 runs). It adds one line per struct literal (about 53), not 3 to 8, and keeps
crates/lw-model/src/model.rs under 500 lines.

## How to check

Full CI on the CI host; local golden check; perf test `sixty_day` (coordinator).

## Follow-ups from 0228 review r2

- Done (881382e0, `probe/tcp6.rs`). f1 (should): the IPv6 TCP connect maps an immediate `connect(2)` error (local `prohibit` route, LSM/BPF denial: EACCES/EPERM; `blackhole` route: EINVAL) as network loss, while ICMPv6 and DNS keep it local. Do the non-blocking connect by hand (socket2): an immediate error uses `Stage::Open`, only the error after EINPROGRESS uses `Stage::TcpConnect`. Fix before 0462 records IPv6 data.
- Done as a stated trade-off (ADR 0012 addendum 2026-12-10 item 1). f2 (nit): a local OUTPUT `REJECT --reject-with icmp6-adm-prohibited` looks like a router reject (EACCES at recv). Read the error origin (IPV6_RECVERR, SO_EE_OFFENDER) or state the trade-off in ADR 0012.
- Done (ADR 0012 addendum 2026-12-10 item 1; CHANGELOG 0462 line). f3 (nit): ADR 0012 addendum (line ~234) must state the by-stage rule; CHANGELOG must name `prohibited` and `tcp_failed`.

## Decisions (coordinator, owner may revert), review r1

- f1 (must): each path asks only the AAAA servers of its own link, then the global ones. Not the
  IPv4 `shared` rule: with no server in common (paths on different networks, the failing case)
  that rule gives every server to every path, so the defect stays.
- f3: `dns6_class` (`host` or `public`, optional, set when `dns6` is) is stored by ADR 0012
  rule 6; the resolver address is never stored.
- f6: moved to task 0486 (guest view fails closed).
- f7: accepted; the live lag is a row in docs/LIMITS.md. Stored data is not changed.
- The neon review is pending (quota); run it on master later.
