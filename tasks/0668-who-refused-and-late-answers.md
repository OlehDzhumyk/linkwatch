---
id: 0668
title: "Probe answers: who refused, and answers that come late"
status: done
priority: p1
size: m
depends: 0641, 0667
branch: t3/task-0668
---

## Why

Today a router that answers "no route" and an answer after 900 ms are both stored as `timeout`. This is the greatest loss of data in the specification.
Specification: [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md), rows A1 to A3, rule 3 of section 1.

## Done when

- [x] `ProbeResult.refused` (optional): role of the sender (`gateway`, `isp_hop`, `own`, `private`, `public`, `other`), ICMP type and code. No address. For the IPv4 and the IPv6 echo.
- [x] After a refusal that today's kernel path ignores, the probe waits for an answer until its time limit, as today. `ok`, `err`, `rtt_ms` and the path state do not change. A table test compares each ICMP code with master.
- [x] Event `late_reply`: path, probe kind, index of the target, time of the tick, RTT. The socket stays open 3 s more. At most 64 such sockets; the count of the rest is stored.
- [x] The rate bound is 60 events, then 1 per 10 s with a count.
- [x] Event `reply_ttl`: only after three equal values that differ from the last stored value.
- [x] The error queue of task 0641 (send stamps) and the refusals are kept apart by their origin. One test has both in one queue.
- [x] The bundle has each event without an address.
- [x] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [x] The brief has the context list of `docs/process/coordinator.md`; the row of this task in section 5 of the specification is the start.
- [x] V18: count of echo answers with a wrong token (docs/design/collection-inventory.md).
- [x] A guest sees no new address, name or raw total (test).
- [x] The event rate uses `Budget` of `crates/lw-sense/src/budget.rs`. In that file (review 0752, f1 to f4): the comment says that `now_ns` must not go back, the comment on sleep names Linux only, `#[must_use]` on `admit`, `due` and `flush`, and the comment of `refill_ns` says "over 0".

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated.

Files you own: `crates/lw-sense/src/budget.rs`, `crates/lw-sense/src/probe/icmp.rs`, `crates/lw-sense/src/probe/icmp6.rs`, `crates/lw-sense/src/probe/icmp/**`, `crates/lw-sense/src/probe/echo.rs`, `crates/lw-sense/src/probe/echo_tests.rs`, `crates/lw-sense/src/probe/echo_stamp_tests.rs`, `crates/lw-sense/src/probe/stamp.rs`, `crates/lw-sense/src/probe/stamp_other.rs`, `crates/lw-sense/src/probe/stamp_tests.rs`, `crates/lw-sense/src/probe/v6.rs`, `crates/lw-sense/src/probe/mod.rs`, new `crates/lw-sense/src/probe/late.rs`, `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model/probe.rs`, new `crates/lw-model/src/model/probe_detail.rs`, `crates/lw-run/src/tick.rs` (it must become smaller), new `crates/lw-run/src/tick/late.rs`, `crates/lw-run/src/tick/echo4.rs`, `crates/lw-run/src/tick/ipv6.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (two event kinds), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-store/src/evidence/redact_tests.rs`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `crates/lw-store/src/compat_tests.rs`, `testdata/compat/session-fields.txt`, `testdata/compat/api-fields.txt`, `src/web/ui/src/api/**` (generated), `src/web/ui/dist/**` (generated), `docs/CONTRACTS.md`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0668-*.md`

## Follow-ups

- The CI container refuses ping sockets, so no test sees a real ICMP error of a router on a real ping socket. The tests use an error from the kernel (a closed UDP port) and built entries.
- `refused` of the internet targets has no field: task 0669 decides on results for each target.
- The IPv6 probe results are not in the evidence bundle (an older decision), so `refused` of `gw6` is not there.
- A session after a split does not repeat the TTL of each target.
